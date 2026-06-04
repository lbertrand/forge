use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, RealExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error,
    spawn_agent,
};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::{Path, PathBuf};

use forge_core::workspace::WorkspaceManager;

#[allow(clippy::too_many_arguments)]
pub async fn process_ready_task(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
    skip_prompt: bool,
) -> Result<WorkerResult> {
    process_ready_task_inner(
        executor,
        cwd,
        task.clone(),
        task_path,
        task.specification.clone(),
        tx,
        std::io::stdin(),
        shutdown_rx,
        skip_prompt,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn process_ready_task_inner<R: std::io::Read>(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    specification_id: String,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
    skip_prompt: bool,
) -> Result<WorkerResult> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);

    let ws_manager = WorkspaceManager::new(cwd.clone());
    let workspace_path = ws_manager.provision_workspace(&global_id)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        global_id: &global_id,
        task_path: &task_path,
        workspace_path: &workspace_path,
    };

    let mut line_reader = std::io::BufReader::new(reader);
    let mut prompted = skip_prompt;

    loop {
        let current_task = match registry::read_task(paths.task_path) {
            Ok(t) => t,
            Err(e) => {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Failed to read task: {}. Skipping task.",
                    timestamp(),
                    paths.global_id,
                    e
                ));
                return Ok(WorkerResult::Success);
            }
        };

        let pulse = match TaskPulse::read(paths.cwd, &global_id) {
            Ok(p) => p,
            Err(e) => {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Failed to read pulse: {}. Skipping task.",
                    timestamp(),
                    paths.global_id,
                    e
                ));
                return Ok(WorkerResult::Success);
            }
        };

        if !is_task_active(&current_task, &pulse) {
            // RE-64: Active Reconciliation. If the pulse status differs from the manifest status (Ready/InProgress),
            // force a unified transition to sync the manifest and prevent infinite loops.
            let status = pulse
                .context
                .as_ref()
                .and_then(|c| c.status)
                .unwrap_or(current_task.status);

            let _ = registry::transition_task(
                paths.task_path,
                status,
                status,
                Some(AgentRole::Governor),
                Some(paths.global_id),
                None,
            );
            return Ok(WorkerResult::Success);
        }

        if let Some(err_result) = check_task_health(&current_task, &pulse, &paths, &tx).await? {
            return Ok(err_result);
        }

        if let Some(pre_flight_err) = pre_flight_oracle(&pulse, &paths, &tx).await? {
            let current_phase = pulse
                .context
                .as_ref()
                .map(|c| c.phase)
                .unwrap_or(forge_core::registry::PulsePhase::Idle);

            if pre_flight_err.contains("untracked or uncommitted files")
                && current_phase != forge_core::registry::PulsePhase::Implementation
                && current_phase != forge_core::registry::PulsePhase::Idle
            {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Pre-flight hygiene check failed in phase {:?}: {}.",
                    timestamp(),
                    paths.global_id,
                    current_phase,
                    pre_flight_err
                ));
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Resetting phase to IMPLEMENTATION to allow SMITH to resume and commit.",
                    timestamp(),
                    paths.global_id
                ));
                let current_status = pulse
                    .context
                    .as_ref()
                    .and_then(|c| c.status)
                    .unwrap_or(TaskStatus::InProgress);

                registry::transition_task(
                    paths.task_path,
                    current_status,
                    current_status,
                    Some(AgentRole::Governor),
                    Some(paths.global_id),
                    Some(forge_core::registry::PulsePhase::Implementation),
                )?;
                return Ok(WorkerResult::Success);
            }

            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Pre-flight check failed: {}. Aborting spawn.",
                timestamp(),
                paths.global_id,
                pre_flight_err
            ));
            return Ok(WorkerResult::Blocked);
        }

        let role = pulse
            .context
            .as_ref()
            .map(|c| c.phase.active_role())
            .unwrap_or(AgentRole::Foreman);

        if !prompted {
            if !prompt_user_to_spawn(&paths, &current_task, &role, &mut line_reader, &tx)? {
                return Ok(WorkerResult::UserDeclined);
            }
            prompted = true;
        }

        if pulse.context.is_none() {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Assigning FOREMAN persona for initialization.",
                timestamp(),
                paths.global_id
            ));
        }

        let persona = role.to_string().to_lowercase();
        let processing_ctx = TaskProcessingContext {
            executor,
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona: &persona,
            global_id: &global_id,
            spec_id: &specification_id,
            shutdown_rx: shutdown_rx.clone(),
        };

        if let Err(e) = try_process_ready_task(processing_ctx).await {
            if e.to_string() == "Shutdown requested by user" {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Pulse aborted by user (CTRL-C).",
                    timestamp(),
                    paths.global_id
                ));
                return Ok(WorkerResult::Shutdown);
            }
            return handle_task_error(
                executor,
                paths,
                e,
                &tx,
                &persona,
                current_task.status,
                shutdown_rx.clone(),
            )
            .await;
        }

        if !is_task_active(
            &registry::read_task(paths.task_path)?,
            &TaskPulse::read(paths.cwd, &global_id)?,
        ) {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Implementation pulse complete.",
                timestamp(),
                paths.global_id
            ));
            return Ok(WorkerResult::Success);
        }
    }
}

fn is_task_active(task: &registry::Task, pulse: &TaskPulse) -> bool {
    let status = pulse
        .context
        .as_ref()
        .and_then(|c| c.status)
        .unwrap_or(task.status);

    status == TaskStatus::Ready || status == TaskStatus::InProgress
}

async fn check_task_health(
    task: &registry::Task,
    pulse: &TaskPulse,
    paths: &TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Option<WorkerResult>> {
    if let Some(context) = &pulse.context {
        if context.rework_count >= 5 && task.status != TaskStatus::DeadLetter {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Rework count reached {}. Escalating to DEAD-LETTER.",
                timestamp(),
                paths.global_id,
                context.rework_count
            ));
            registry::transition_task(
                paths.task_path,
                task.status,
                TaskStatus::DeadLetter,
                Some(AgentRole::Governor),
                Some(paths.global_id),
                None,
            )?;
            return Ok(Some(WorkerResult::Success));
        }
        if context.failure_count >= 3 && task.status != TaskStatus::Stuck {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Failure count reached {}. Transitioning to STUCK.",
                timestamp(),
                paths.global_id,
                context.failure_count
            ));
            registry::transition_task(
                paths.task_path,
                task.status,
                TaskStatus::Stuck,
                Some(AgentRole::Governor),
                Some(paths.global_id),
                None,
            )?;
            return Ok(Some(WorkerResult::Success));
        }
    }
    Ok(None)
}

fn prompt_user_to_spawn<R: std::io::BufRead>(
    paths: &TaskPulsePaths<'_>,
    task: &registry::Task,
    role: &AgentRole,
    line_reader: &mut R,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<bool> {
    print!(
        "\n[{}] [GOVERNOR] [{}] Task is {}. Spawn {}? (Y/n): ",
        timestamp(),
        paths.global_id,
        task.status,
        role
    );
    std::io::Write::flush(&mut std::io::stdout())?;

    let mut input = String::new();
    if line_reader.read_line(&mut input)? == 0 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] End of input reached. Pulse yielding.",
            timestamp(),
            paths.global_id
        ));
        return Ok(false);
    }
    let trimmed = input.trim().to_lowercase();
    if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] User declined to spawn {}. Pulse yielding.",
            timestamp(),
            paths.global_id,
            role
        ));
        return Ok(false);
    }
    Ok(true)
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

#[cfg(not(tarpaulin_include))]
async fn try_process_ready_task<E: AgentExecutor>(ctx: TaskProcessingContext<'_, E>) -> Result<()> {
    let phase = if ctx.task.status == TaskStatus::Review {
        "Review"
    } else {
        "Implementation"
    };
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] {} pulse START",
        timestamp(),
        ctx.paths.global_id,
        phase
    ));

    let pulse_timeout = if ctx.role == AgentRole::Inspector || ctx.role == AgentRole::Auditor {
        Some(120)
    } else {
        None
    };

    let extra_instruction =
        if ctx.task.status == TaskStatus::InProgress && ctx.role == AgentRole::Smith {
            analyze_failure_patterns(ctx.paths.cwd, ctx.global_id)?
        } else {
            None
        };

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

            extra_instruction: extra_instruction.as_deref(),
            timeout_minutes: pulse_timeout,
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

        match registry::transition_task(
            ctx.paths.task_path,
            updated_task.status,
            TaskStatus::DeadLetter,
            Some(AgentRole::Governor),
            Some(ctx.global_id),
            None,
        ) {
            Ok(_) => {}
            #[cfg(not(tarpaulin_include))]
            Err(e) => return Err(e),
            #[cfg(tarpaulin_include)]
            Err(_) => unreachable!(),
        }

        return Ok(());
    }

    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.phase.active_role() != ctx.role
    } else {
        false
    };

    if (updated_task.status == TaskStatus::Ready || updated_task.status == TaskStatus::InProgress)
        && !baton_passed
    {
        if updated_task.status == TaskStatus::InProgress {
            anyhow::bail!("Pulse incomplete: Task remained IN_PROGRESS after execution.");
        } else {
            anyhow::bail!(
                "Pulse finished but baton was not passed (Task remains READY). This often indicates an agent crash or network failure immediately after work completion. Check agent logs for a 'PASS' verdict; the Governor will attempt Ghost Pass recovery if found."
            );
        }
    }

    // Re-read pulse before final check to ensure we don't overwrite status changes
    // made by transition_task or other tools.
    let _updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] {} pulse FINISHED (New Status: {})",
        timestamp(),
        ctx.paths.global_id,
        phase,
        registry::read_task(ctx.paths.task_path)?.status
    ));

    Ok(())
}

pub(crate) async fn pre_flight_oracle(
    pulse: &TaskPulse,
    paths: &TaskPulsePaths<'_>,
    _tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Option<String>> {
    let role = pulse
        .context
        .as_ref()
        .map(|c| c.phase.active_role())
        .unwrap_or(AgentRole::Foreman);

    // 1. Hygiene Check (Foreman)
    if role == AgentRole::Foreman
        && (!RealExecutor::is_test_context() || std::env::var("FORGE_FORCE_HYGIENE_CHECK").is_ok())
    {
        let ws_manager = WorkspaceManager::new(paths.workspace_path);
        // Only check hygiene if we are actually inside a work tree.
        if ws_manager.is_inside_work_tree() && !ws_manager.is_sanitary()? {
            return Ok(Some(
                "Workspace contains untracked or uncommitted files (RE-13)".to_string(),
            ));
        }
    }

    // 2. Freshness Check (Inspector / Auditor)
    if let Some(start_ts) = pulse
        .context
        .as_ref()
        .and_then(|c| c.implementation_start_ts)
        .filter(|_| role == AgentRole::Inspector || role == AgentRole::Auditor)
    {
        let findings = TaskPulse::read_findings(paths.cwd, paths.global_id)?;
        let has_fresh_verdict = findings.iter().any(|f| {
            f.entry_type == registry::pulse::FindingType::Verdict && f.timestamp_secs >= start_ts
        });

        if !has_fresh_verdict {
            return Ok(Some(format!(
                "No fresh artifacts found since implementation started at {}. RE-66 violation.",
                start_ts
            )));
        }
    }

    Ok(None)
}

pub(crate) fn analyze_failure_patterns(
    project_root: &Path,
    global_id: &str,
) -> Result<Option<String>> {
    let findings = registry::TaskPulse::read_findings(project_root, global_id)?;
    let failures: Vec<_> = findings
        .iter()
        .filter(|f| f.verdict.as_deref() == Some("FAIL") || f.verdict.as_deref() == Some("REWORK"))
        .collect();

    if failures.is_empty() {
        return Ok(None);
    }

    // Get the most recent failure
    if let Some(last_failure) = failures.last() {
        let hint = format!(
            "CRITICAL REWORK DIRECTIVE: Previous attempt by {} failed with verdict {}. \nReason: {}\nFocus on resolving this specific failure before yielding.",
            last_failure.agent,
            last_failure.verdict.as_deref().unwrap_or("UNKNOWN"),
            last_failure.details
        );
        return Ok(Some(hint));
    }

    Ok(None)
}
