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
                let name = p.parent()?.file_name()?.to_str()?.to_string();
                Some(name)
            } else {
                Some(stem.split('_').next().unwrap_or(stem).to_string())
            }
        })
        .unwrap_or_else(|| "UNKNOWN".to_string());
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
            spec_id: &spec_id,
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

        // Check if baton exists for next agent
        if next_role.is_none() || updated_task.status != TaskStatus::Review {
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
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    // Check for logical impossibility in findings.log
    let findings = registry::TaskPulse::read_findings(ctx.paths.cwd, ctx.global_id)?;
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
        )?;

        return Ok(());
    }

    // Handle routing based on PulsePhase (RE-47, S0015 T06)
    if let Some(context) = &updated_pulse.context {
        match context.phase {
            PulsePhase::Proposed => {
                let _ = ctx.tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Review APPROVED. Transitioning to APPROVED.",
                    timestamp(),
                    ctx.paths.global_id
                ));
                registry::transition_task(
                    ctx.paths.task_path,
                    updated_task.status,
                    TaskStatus::Approved,
                    Some(AgentRole::Governor),
                    Some(ctx.global_id),
                )?;
            }
            PulsePhase::ReworkRequired => {
                let _ = ctx.tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Review REJECTED. Transitioning to READY for rework.",
                    timestamp(),
                    ctx.paths.global_id
                ));
                registry::transition_task(
                    ctx.paths.task_path,
                    updated_task.status,
                    TaskStatus::Ready,
                    Some(AgentRole::Governor),
                    Some(ctx.global_id),
                )?;
            }
            _ => {}
        }
    }

    let updated_task = registry::read_task(ctx.paths.task_path)?;
    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.phase.active_role() != ctx.role || updated_task.status != TaskStatus::Review
    } else {
        false
    };

    if updated_task.status == TaskStatus::Review && !baton_passed {
        anyhow::bail!("Review pulse incomplete: baton was not passed.");
    }

    // Re-read pulse before final write to ensure we don't overwrite status changes
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {}). Awaiting Director Approval.",
        timestamp(),
        ctx.paths.global_id,
        updated_task.status
    ));

    updated_pulse.write(ctx.paths.cwd, ctx.global_id)?;

    Ok(())
}
