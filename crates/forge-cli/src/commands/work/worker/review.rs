use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error,
    propagate_findings, spawn_agent,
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
        let mut pulse = TaskPulse::read(paths.cwd, &global_id)?;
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

        // Enforce Stop-the-Line mandate (RE-41, S0012 2.1) via unified escalation check
        let ctx = TaskProcessingContext {
            executor,
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona: &role.to_string().to_lowercase(),
            global_id: &global_id,
            spec_id,
            shutdown_rx: shutdown_rx.clone(),
        };

        if check_escalation(&ctx, &current_task, &pulse, &[]).await? {
            // Propagate findings before early exit (RE-10)
            let findings = registry::TaskPulse::read_findings(paths.cwd, paths.global_id)?;
            propagate_findings(&mut pulse, findings);

            // Re-read status from disk as it was transitioned by check_escalation
            let disk_status = registry::get_task_status(paths.task_path, &global_id);
            if let Some(context) = &mut pulse.context {
                context.status = Some(disk_status);
            }
            pulse.write(paths.cwd, paths.global_id)?;
            return Ok(WorkerResult::Success);
        }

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

        let persona_string = role.to_string().to_lowercase();
        let persona = persona_string.as_str();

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

    let facility_context_path = ctx.paths.cwd.join("GEMINI.md");
    let manifest_path = ctx.paths.cwd.join("forge/registry/manifest.json");

    spawn_agent(
        ctx.executor,
        SpawnConfig {
            project_root: ctx.paths.cwd,
            workspace_path: ctx.paths.workspace_path,
            task_id: Some(ctx.paths.task_id),
            global_id: Some(ctx.global_id),
            specification_id: Some(ctx.spec_id),
            blueprint_id: Some(&ctx.task.blueprint),
            persona_name: ctx.persona,
            is_interactive: false,

            extra_instruction: None,
            timeout_minutes: Some(120),
            task_path: Some(ctx.paths.task_path),
            blueprint_path: ctx.paths.blueprint_path,
            specification_path: ctx.paths.specification_path,
            vision_path: ctx.paths.vision_path,
            facility_context_path: if facility_context_path.exists() {
                Some(&facility_context_path)
            } else {
                None
            },
            manifest_path: if manifest_path.exists() {
                Some(&manifest_path)
            } else {
                None
            },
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

    // 2. DEAD-LETTER: Check for excessive rework (rework_count >= 5)
    if let Some(context) = updated_pulse
        .context
        .as_ref()
        .filter(|c| c.rework_count >= 5)
    {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Rework count reached {}. Escalating to DEAD-LETTER.",
            timestamp(),
            ctx.paths.global_id,
            context.rework_count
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

    // 3. STUCK: Check for persistent protocol violations (failure_count >= 3)
    if let Some(context) = updated_pulse
        .context
        .as_ref()
        .filter(|c| c.failure_count >= 3)
    {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Persistent failures detected (count: {}). Transitioning to STUCK.",
            timestamp(),
            ctx.paths.global_id,
            context.failure_count
        ));

        // RE-38: Crisis Escalation - Spawn Planner
        let instruction = format!(
            "TASK STUCK: Task {} reached failure threshold (3). Manual intervention or blueprint revision required.",
            ctx.paths.global_id
        );

        let _ = spawn_agent(
            ctx.executor,
            SpawnConfig {
                project_root: ctx.paths.cwd,
                workspace_path: ctx.paths.workspace_path,
                task_id: Some(ctx.paths.task_id),
                global_id: Some(ctx.global_id),
                specification_id: Some(ctx.spec_id),
                blueprint_id: Some(&updated_task.blueprint),
                persona_name: "planner",
                is_interactive: false,
                extra_instruction: Some(&instruction),
                timeout_minutes: None,
                task_path: Some(ctx.paths.task_path),
                blueprint_path: ctx.paths.blueprint_path,
                specification_path: ctx.paths.specification_path,
                vision_path: ctx.paths.vision_path,
                facility_context_path: None,
                manifest_path: None,
            },
            ctx.shutdown_rx.clone(),
        )
        .await;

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
mod tests {
    use super::*;
    use crate::commands::work::worker::executor::MockExecutor;
    use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
    use std::path::{Path, PathBuf};
    use tempfile::tempdir;
    use tokio::sync::mpsc;
    use tokio::sync::watch;

    fn setup_test_env(cwd: &Path, global_id: &str) -> PathBuf {
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        // Create workspace directory to bypass git worktree requirement
        let ws_dir = cwd.join("forge/.runtime/workspaces").join(global_id);
        std::fs::create_dir_all(&ws_dir).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(cwd, global_id).unwrap();
        task_path
    }

    #[tokio::test]
    async fn test_check_escalation_dead_letter() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let findings = vec![registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            agent: "inspector".to_string(),
            entry_type: registry::pulse::FindingType::Verdict,
            verdict: Some("LOGICALLY_IMPOSSIBLE".to_string()),
            details: "This task is impossible".to_string(),
            data: None,
            extra: Default::default(),
        }];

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

        let task = registry::read_task(&task_path).unwrap();
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        let escalated = check_escalation(&ctx, &task, &pulse, &findings)
            .await
            .unwrap();
        assert!(escalated);

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn test_check_escalation_stuck() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                failure_count: 3,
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

        let task = registry::read_task(&task_path).unwrap();
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        let escalated = check_escalation(&ctx, &task, &pulse, &[]).await.unwrap();
        assert!(escalated);

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);

        // Verify planner was spawned (RE-38)
        assert_eq!(
            executor
                .call_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[tokio::test]
    async fn test_try_process_review_task_findings_propagation() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        // Write findings to log
        let findings_log_dir = cwd.join("forge/.runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&findings_log_dir).unwrap();
        let findings_log_path = findings_log_dir.join("findings.log");
        let finding1 = registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            agent: "inspector".to_string(),
            entry_type: registry::pulse::FindingType::Verdict,
            verdict: None,
            details: "Finding 1".to_string(),
            data: None,
            extra: Default::default(),
        };
        let finding2 = registry::pulse::FindingLogEntry {
            timestamp_secs: 123457,
            agent: "inspector".to_string(),
            entry_type: registry::pulse::FindingType::Verdict,
            verdict: None,
            details: "Finding 2".to_string(),
            data: None,
            extra: Default::default(),
        };
        std::fs::write(
            &findings_log_path,
            serde_json::to_string(&finding1).unwrap()
                + "\n"
                + &serde_json::to_string(&finding2).unwrap()
                + "\n",
        )
        .unwrap();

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

        let task = registry::read_task(&task_path).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // We need to simulate the pulse state change so baton_passed check passes
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Audit; // Baton passed to Audit
        }
        pulse.write(&cwd, global_id).unwrap();

        try_process_review_task(ctx).await.unwrap();

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let evidence = final_pulse
            .context
            .unwrap()
            .extra
            .get("evidence")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(evidence.len(), 2);
    }

    #[tokio::test]
    async fn test_try_process_review_task_baton_not_passed() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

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

        let task = registry::read_task(&task_path).unwrap();

        // Set pulse phase to Inspection so baton_passed check fails if it remains Inspection
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Inspection;
        }
        pulse.write(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // Do NOT update pulse, so baton is NOT passed (phase remains Review/Inspector)
        let result = try_process_review_task(ctx).await;
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Review pulse incomplete: baton was not passed."
        );
    }

    #[tokio::test]
    async fn test_process_review_task_shutdown() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let mut executor = MockExecutor::new(false);
        executor.error_message = Some("Shutdown requested by user".to_string());

        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = registry::read_task(&task_path).unwrap();
        let reader = std::io::Cursor::new("y\n");

        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        let result = process_review_task_inner(
            &executor,
            cwd,
            task,
            task_path,
            None,
            Some(spec_path),
            None,
            tx,
            reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Shutdown);
        let _msg = rx.recv().await.unwrap(); // Start msg
        let msg = rx.recv().await.unwrap(); // Shutdown msg
        assert!(msg.contains("Pulse aborted by user"));
    }

    #[tokio::test]
    async fn test_transition_to_proposed_successful() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        // Simulate Chief finished and pulse phase set to Review (waiting for transition to Proposed)
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Review;
        }
        pulse.write(&cwd, global_id).unwrap();

        let task = registry::read_task(&task_path).unwrap();

        // Use process_review_task_inner with a reader that accepts to continue
        let reader = std::io::Cursor::new("y\n");

        // We need a fake specification path to get the correct global_id (S0001-...)
        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        process_review_task_inner(
            &executor,
            cwd.clone(),
            task,
            task_path.clone(),
            None,
            Some(spec_path),
            None,
            tx,
            reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Proposed);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(final_pulse.context.unwrap().phase, PulsePhase::Proposed);
    }

    #[tokio::test]
    async fn test_check_escalation_rework_count() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                rework_count: 5,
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

        let task = registry::read_task(&task_path).unwrap();
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        let escalated = check_escalation(&ctx, &task, &pulse, &[]).await.unwrap();
        assert!(escalated, "Should escalate when rework_count >= 5");

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn test_try_process_review_task_multiple_agent_findings() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        // Write findings from different agents to log
        let findings_log_dir = cwd.join("forge/.runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&findings_log_dir).unwrap();
        let findings_log_path = findings_log_dir.join("findings.log");
        let finding_inspector = registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            agent: "inspector".to_string(),
            entry_type: registry::pulse::FindingType::Verdict,
            verdict: None,
            details: "Inspector finding".to_string(),
            data: None,
            extra: Default::default(),
        };
        let finding_auditor = registry::pulse::FindingLogEntry {
            timestamp_secs: 123457,
            agent: "auditor".to_string(),
            entry_type: registry::pulse::FindingType::Verdict,
            verdict: None,
            details: "Auditor finding".to_string(),
            data: None,
            extra: Default::default(),
        };
        std::fs::write(
            &findings_log_path,
            serde_json::to_string(&finding_inspector).unwrap()
                + "\n"
                + &serde_json::to_string(&finding_auditor).unwrap()
                + "\n",
        )
        .unwrap();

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

        let task = registry::read_task(&task_path).unwrap();

        // Simulate baton passed
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Proposed;
        }
        pulse.write(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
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

        try_process_review_task(ctx).await.unwrap();

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let evidence = final_pulse
            .context
            .unwrap()
            .extra
            .get("evidence")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(evidence.len(), 2);

        let agents: Vec<&str> = evidence
            .iter()
            .map(|e| e.get("agent").unwrap().as_str().unwrap())
            .collect();
        assert!(agents.contains(&"inspector"));
        assert!(agents.contains(&"auditor"));
    }

    #[tokio::test]
    async fn test_process_review_task_user_declined() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = registry::read_task(&task_path).unwrap();
        let reader = std::io::Cursor::new("n\n");

        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        let result = process_review_task_inner(
            &executor,
            cwd,
            task,
            task_path,
            None,
            Some(spec_path),
            None,
            tx,
            reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("User declined to spawn"));
    }

    #[tokio::test]
    async fn test_process_review_task_error_handling() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let mut executor = MockExecutor::new(false);
        executor.error_message = Some("Agent execution failed".to_string());

        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = registry::read_task(&task_path).unwrap();
        let reader = std::io::Cursor::new("y\n");

        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        let result = process_review_task_inner(
            &executor,
            cwd.clone(),
            task,
            task_path,
            None,
            Some(spec_path),
            None,
            tx,
            reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
        let _msg1 = rx.recv().await.unwrap(); // Start msg
        let msg2 = rx.recv().await.unwrap(); // Error msg from handle_task_error
        assert!(msg2.contains("Agent Error: Agent execution failed"));

        // Verify failure_count incremented
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(pulse.context.unwrap().failure_count, 1);
    }

    #[tokio::test]
    async fn test_process_review_task_public_entry() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = registry::read_task(&task_path).unwrap();

        // This will yield because of stdin, but we just want to cover the entry point
        let _ = process_review_task(
            &executor,
            cwd,
            task,
            task_path,
            None,
            None,
            None,
            tx,
            shutdown_rx,
        )
        .await;
    }

    #[tokio::test]
    async fn test_process_review_task_not_in_review() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);
        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        // Manually update task status to InProgress
        let mut task = registry::read_task(&task_path).unwrap();
        task.status = TaskStatus::InProgress;
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let reader = std::io::Cursor::new("y\n");

        let result = process_review_task_inner(
            &executor,
            cwd,
            task,
            task_path,
            None,
            Some(spec_path),
            None,
            tx,
            reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
    }

    #[tokio::test]
    async fn test_try_process_review_task_escalation_branch() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let task = registry::read_task(&task_path).unwrap();

        // Set failure_count to 3 in pulse to trigger escalation in check_escalation
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.failure_count = 3;
        }
        pulse.write(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths: TaskPulsePaths {
                cwd: &cwd,
                task_id: "T01",
                global_id,
                task_path: &task_path,
                blueprint_path: None,
                specification_path: None,
                vision_path: None,
                workspace_path: &cwd,
            },
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // try_process_review_task should return Ok but task status should be STUCK
        try_process_review_task(ctx).await.unwrap();

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);
    }
}
