use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error, spawn_agent,
};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

#[allow(clippy::too_many_arguments)]
pub async fn process_ready_task(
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
    process_ready_task_inner(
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
pub async fn process_ready_task_inner<R: std::io::Read>(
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

        let next_role = pulse.context.as_ref().map(|c| c.phase.active_role());

        // Enforce Stop-the-Line mandate (RE-41, S0012 2.1)
        if let Some(context) = &pulse.context {
            if context.rework_count >= 5 && current_task.status != TaskStatus::DeadLetter {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Rework count reached {}. Escalating to DEAD-LETTER.",
                    timestamp(),
                    paths.global_id,
                    context.rework_count
                ));

                match registry::transition_task(
                    paths.task_path,
                    current_task.status,
                    TaskStatus::DeadLetter,
                    Some(AgentRole::Governor),
                    Some(paths.global_id),
                    None,
                ) {
                    Ok(_) => {}
                    #[cfg(not(tarpaulin_include))]
                    Err(e) => return Err(e),
                    #[cfg(tarpaulin_include)]
                    Err(_) => unreachable!(),
                }

                return Ok(WorkerResult::Success);
            }

            if context.failure_count >= 3 && current_task.status != TaskStatus::Stuck {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Failure count reached {}. Transitioning to STUCK.",
                    timestamp(),
                    paths.global_id,
                    context.failure_count
                ));

                match registry::transition_task(
                    paths.task_path,
                    current_task.status,
                    TaskStatus::Stuck,
                    Some(AgentRole::Governor),
                    Some(paths.global_id),
                    None,
                ) {
                    Ok(_) => {}
                    #[cfg(not(tarpaulin_include))]
                    Err(e) => return Err(e),
                    #[cfg(tarpaulin_include)]
                    Err(_) => unreachable!(),
                }

                return Ok(WorkerResult::Success);
            }
        }

        if current_task.status != TaskStatus::Ready
            && current_task.status != TaskStatus::InProgress
            && !(current_task.status == TaskStatus::Review
                && (next_role == Some(AgentRole::Chief) || next_role == Some(AgentRole::Foreman)))
            && !(current_task.status == TaskStatus::Proposed
                && next_role == Some(AgentRole::Foreman))
        {
            return Ok(WorkerResult::Success);
        }

        let role = if let Some(context) = &pulse.context {
            context.phase.active_role()
        } else {
            AgentRole::Foreman
        };

        print!(
            "\n[{}] [GOVERNOR] [{}] Task is {}. Spawn {}? (Y/n): ",
            timestamp(),
            paths.global_id,
            current_task.status,
            role
        );
        std::io::Write::flush(&mut std::io::stdout())?;

        let mut input = String::new();
        use std::io::BufRead;
        if line_reader.read_line(&mut input)? == 0 {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] End of input reached. Pulse yielding.",
                timestamp(),
                paths.global_id
            ));
            return Ok(WorkerResult::UserDeclined);
        }
        let trimmed = input.trim().to_lowercase();
        if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] User declined to spawn {}. Pulse yielding.",
                timestamp(),
                paths.global_id,
                role
            ));
            return Ok(WorkerResult::UserDeclined);
        }

        // Send messages AFTER interactive check so they don't interleave with the prompt
        if pulse.context.is_none() {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Assigning FOREMAN persona for initialization.",
                timestamp(),
                paths.global_id
            ));
        }

        let persona_string = role.to_string().to_lowercase();
        let persona = persona_string.as_str();

        let processing_ctx = TaskProcessingContext {
            executor,
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona,
            global_id: &global_id,
            spec_id,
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

        // Check if task status has transitioned away from implementation OR review
        let current_task = registry::read_task(paths.task_path)?;
        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let next_role = pulse.context.as_ref().map(|c| c.phase.active_role());

        if current_task.status != TaskStatus::Ready
            && current_task.status != TaskStatus::InProgress
            && !(current_task.status == TaskStatus::Review
                && (next_role == Some(AgentRole::Chief) || next_role == Some(AgentRole::Foreman)))
            && !(current_task.status == TaskStatus::Proposed
                && next_role == Some(AgentRole::Foreman))
        {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Task transitioned to {}. Implementation pulse complete.",
                timestamp(),
                paths.global_id,
                current_task.status
            ));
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
            timeout_minutes: pulse_timeout,
            task_path: Some(ctx.paths.task_path),
            blueprint_path: ctx.paths.blueprint_path,
            specification_path: ctx.paths.specification_path,
            vision_path: ctx.paths.vision_path,
            facility_context_path: None,
            manifest_path: None,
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
