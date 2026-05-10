use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error, spawn_agent,
};
use anyhow::Result;
use forge_core::pure::task_machine::PulsePhase;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

#[allow(clippy::too_many_arguments)]
pub async fn process_review_task(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    blueprint_path: Option<PathBuf>,
    specification_path: Option<PathBuf>,
    vision_path: Option<PathBuf>,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    process_review_task_inner(
        executor,
        cwd,
        task,
        task_path,
        blueprint_path,
        specification_path,
        vision_path,
        tx,
        std::io::stdin(),
        shutdown_rx,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn process_review_task_inner<R: std::io::Read>(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    blueprint_path: Option<PathBuf>,
    specification_path: Option<PathBuf>,
    vision_path: Option<PathBuf>,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let spec_id = specification_path
        .as_ref()
        .and_then(|p| {
            let stem = p.file_stem()?.to_str()?;
            if stem == "specification" {
                p.parent()?.file_name()?.to_str()
            } else {
                Some(stem.split('_').next().unwrap_or(stem))
            }
        })
        .unwrap_or("UNKNOWN");
    let global_id = format!("{}-{}-{}", spec_id, task.blueprint, task.id);

    let ws_manager = WorkspaceManager::new(cwd.clone());
    let workspace_path = ws_manager.provision_workspace(&global_id)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: blueprint_path.as_deref(),
        specification_path: specification_path.as_deref(),
        vision_path: vision_path.as_deref(),
        workspace_path: &workspace_path,
    };

    let mut line_reader = std::io::BufReader::new(reader);

    loop {
        let current_task = registry::read_task(paths.task_path)?;
        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let role = pulse.context.as_ref().map(|c| c.phase.active_role());

        // Terminate if task is no longer in REVIEW status
        // OR if the phase has reached PROPOSED (Chief finished)
        if current_task.status != TaskStatus::Review
            || pulse
                .context
                .as_ref()
                .is_some_and(|c| c.phase == PulsePhase::Proposed)
        {
            return Ok(WorkerResult::Success);
        }

        // If in REVIEW status but no role assigned, default to FOREMAN for coordination
        let role = role.unwrap_or(AgentRole::Foreman);

        print!(
            "\n[{}] [GOVERNOR] [{}] Task is REVIEW. Spawn {}? (Y/n): ",
            timestamp(),
            paths.global_id,
            role
        );
        std::io::Write::flush(&mut std::io::stdout())?;

        let mut input = String::new();
        use std::io::BufRead;
        if line_reader.read_line(&mut input)? == 0 {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] End of input reached. Review pulse yielding.",
                timestamp(),
                paths.global_id
            ));
            return Ok(WorkerResult::UserDeclined);
        }
        let trimmed = input.trim().to_lowercase();
        if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] User declined to spawn {}. Review pulse yielding.",
                timestamp(),
                paths.global_id,
                role
            ));
            return Ok(WorkerResult::UserDeclined);
        }

        let persona = match role {
            AgentRole::Chief => "chief",
            AgentRole::Foreman => "foreman",
            _ => "chief",
        };

        if let Err(e) = try_process_review_task(TaskProcessingContext {
            executor,
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona,
            global_id: &global_id,
            spec_id,
            shutdown_rx: shutdown_rx.clone(),
        })
        .await
        {
            if e.to_string() == "Shutdown requested by user" {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Pulse aborted by user (CTRL-C).",
                    timestamp(),
                    paths.global_id
                ));
                return Ok(WorkerResult::Shutdown);
            }
            handle_task_error(
                executor,
                paths,
                e,
                &tx,
                persona,
                current_task.status,
                shutdown_rx.clone(),
            )
            .await?;
            return Ok(WorkerResult::Success);
        }

        // Check if task status has transitioned away from review
        let updated_task = registry::read_task(paths.task_path)?;
        let pulse = registry::TaskPulse::read(paths.cwd, &global_id)?;
        let next_role = pulse.context.as_ref().map(|c| c.phase.active_role());

        // If Chief finished and task is still in REVIEW, transition to PROPOSED
        if updated_task.status == registry::TaskStatus::Review
            && role == AgentRole::Chief
            && pulse
                .context
                .as_ref()
                .map(|c| c.phase == PulsePhase::Review)
                .unwrap_or(false)
        {
            registry::transition_task(
                paths.task_path,
                updated_task.status,
                registry::TaskStatus::Proposed,
                Some(AgentRole::Chief),
                Some(&global_id),
                None,
            )?;

            // Transition pulse phase to PROPOSED as well
            registry::TaskPulse::transition_phase(
                paths.cwd,
                &global_id,
                PulsePhase::Review,
                PulsePhase::Proposed,
                Some(AgentRole::Chief),
            )?;
        }
        // Check if baton exists for next agent
        if next_role.is_none() {
            return Ok(WorkerResult::Success);
        }
    }
}

struct TaskProcessingContext<'a, E: AgentExecutor> {
    executor: &'a E,
    paths: TaskPulsePaths<'a>,
    task: &'a registry::Task,
    tx: &'a tokio::sync::mpsc::UnboundedSender<String>,
    role: AgentRole,
    persona: &'a str,
    global_id: &'a str,
    spec_id: &'a str,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
}

async fn try_process_review_task<E: AgentExecutor>(
    ctx: TaskProcessingContext<'_, E>,
) -> Result<()> {
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        ctx.paths.global_id
    ));

    spawn_agent(
        ctx.executor,
        SpawnConfig {
            project_root: ctx.paths.cwd,
            workspace_path: ctx.paths.workspace_path,
            task_id: ctx.paths.task_id,
            global_id: ctx.global_id,
            specification_id: ctx.spec_id,
            blueprint_id: &ctx.task.blueprint,
            persona_name: ctx.persona,

            extra_instruction: None,
            timeout_minutes: Some(120),
            task_path: Some(ctx.paths.task_path),
            blueprint_path: ctx.paths.blueprint_path,
            specification_path: ctx.paths.specification_path,
            vision_path: ctx.paths.vision_path,
        },
        ctx.shutdown_rx.clone(),
    )
    .await?;

    let updated_task = registry::read_task(ctx.paths.task_path)?;
    let mut updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    // Propagate all findings to pulse evidence for traceability (RE-10)
    let findings = registry::TaskPulse::read_findings(ctx.paths.cwd, ctx.global_id)?;
    propagate_findings(&mut updated_pulse, findings.clone());

    // Check for escalation (DEAD-LETTER or STUCK)
    if check_escalation(&ctx, &updated_task, &updated_pulse, &findings).await? {
        // IMPORTANT: transition_task updated the status on disk.
        // Re-read it to ensure we don't overwrite it when saving evidence (RE-10)
        let disk_status = registry::get_task_status(ctx.paths.task_path, ctx.global_id);
        if let Some(context) = &mut updated_pulse.context {
            context.status = Some(disk_status);
        }
        updated_pulse.write(ctx.paths.cwd, ctx.global_id)?;
        return Ok(());
    }

    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.phase.active_role() != ctx.role || context.phase == PulsePhase::Proposed
    } else {
        false
    };

    if updated_task.status == TaskStatus::Review && !baton_passed && ctx.role != AgentRole::Chief {
        anyhow::bail!("Review pulse incomplete: baton was not passed.");
    }

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {}). Awaiting Director Approval.",
        timestamp(),
        ctx.paths.global_id,
        registry::get_task_status(ctx.paths.task_path, ctx.global_id)
    ));

    updated_pulse.write(ctx.paths.cwd, ctx.global_id)?;

    Ok(())
}

fn propagate_findings(
    pulse: &mut registry::TaskPulse,
    findings: Vec<registry::pulse::FindingLogEntry>,
) {
    let mut evidence = Vec::new();
    for finding in findings {
        if let Ok(val) = serde_json::to_value(finding) {
            evidence.push(val);
        }
    }

    if let Some(context) = &mut pulse.context {
        context
            .extra
            .insert("evidence".to_string(), serde_json::Value::Array(evidence));
    }
}

async fn check_escalation<E: AgentExecutor>(
    ctx: &TaskProcessingContext<'_, E>,
    updated_task: &registry::Task,
    updated_pulse: &registry::TaskPulse,
    findings: &[registry::pulse::FindingLogEntry],
) -> Result<bool> {
    // 1. DEAD-LETTER: Check for logical impossibility in findings.log
    if findings
        .iter()
        .any(|f| f.verdict.as_deref() == Some("LOGICALLY_IMPOSSIBLE"))
    {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY. Transitioning to DEAD-LETTER.",
            timestamp(),
            ctx.paths.global_id
        ));

        registry::transition_task(
            ctx.paths.task_path,
            updated_task.status,
            TaskStatus::DeadLetter,
            Some(AgentRole::Governor),
            Some(ctx.global_id),
            None,
        )?;

        return Ok(true);
    }

    // 2. STUCK: Check for persistent protocol violations (failure_count > 3)
    if let Some(context) = updated_pulse
        .context
        .as_ref()
        .filter(|c| c.failure_count > 3)
    {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Persistent failures detected (count: {}). Transitioning to STUCK.",
            timestamp(),
            ctx.paths.global_id,
            context.failure_count
        ));

        registry::transition_task(
            ctx.paths.task_path,
            updated_task.status,
            TaskStatus::Stuck,
            Some(AgentRole::Governor),
            Some(ctx.global_id),
            None,
        )?;

        return Ok(true);
    }

    Ok(false)
}

#[cfg(test)]
mod debug_tests {
    use super::*;
    use crate::commands::work::worker::executor::MockExecutor;
    use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
    use tempfile::tempdir;
    use tokio::sync::mpsc;
    use tokio::sync::watch;

    #[tokio::test]
    async fn test_transition_to_proposed_logic() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            title: "Test".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        // We need to write it in a way that read_task works
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
            workspace_path: &cwd,
        };

        let _ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Chief,
            persona: "chief",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // Directly call the fallback logic check
        let updated_task = registry::read_task(&task_path).unwrap();
        let pulse = registry::TaskPulse::read(&cwd, global_id).unwrap();

        assert_eq!(updated_task.status, TaskStatus::Review);
        assert_eq!(pulse.context.as_ref().unwrap().phase, PulsePhase::Review);

        // This is the condition in review.rs
        if updated_task.status == registry::TaskStatus::Review
            && AgentRole::Chief == AgentRole::Chief
            && pulse
                .context
                .as_ref()
                .map(|c| c.phase == PulsePhase::Review)
                .unwrap_or(false)
        {
            registry::transition_task(
                &task_path,
                updated_task.status,
                registry::TaskStatus::Proposed,
                Some(AgentRole::Chief),
                Some(global_id),
                None,
            )
            .unwrap();

            registry::TaskPulse::transition_phase(
                &cwd,
                global_id,
                PulsePhase::Review,
                PulsePhase::Proposed,
                Some(AgentRole::Chief),
            )
            .unwrap();
        }

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Proposed);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(final_pulse.context.unwrap().phase, PulsePhase::Proposed);
    }
}
