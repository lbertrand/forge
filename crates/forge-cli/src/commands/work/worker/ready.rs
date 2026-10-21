pub(crate) use super::ready_helpers::{
    check_task_health, is_task_active, pre_flight_oracle, prompt_user_to_spawn,
};
use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error, spawn_agent,
};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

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
    let workspace_path = ws_manager.workspace_path(&global_id);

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
                .map_or(forge_core::registry::PulsePhase::Idle, |c| c.phase);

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

        let current_phase = pulse
            .context
            .as_ref()
            .map_or(registry::PulsePhase::Idle, |c| c.phase);

        // Auto-advance pending phases to active verification phases
        if current_phase == registry::PulsePhase::InspectionPending {
            let _ = registry::TaskPulse::transition_phase(
                paths.cwd,
                paths.global_id,
                registry::PulsePhase::InspectionPending,
                registry::PulsePhase::Inspection,
                Some(AgentRole::Governor),
            );
        } else if current_phase == registry::PulsePhase::AuditPending {
            let _ = registry::TaskPulse::transition_phase(
                paths.cwd,
                paths.global_id,
                registry::PulsePhase::AuditPending,
                registry::PulsePhase::Audit,
                Some(AgentRole::Governor),
            );
        }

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

        let role = pulse
            .context
            .as_ref()
            .map_or(AgentRole::Foreman, |c| c.phase.active_role());

        let runtime_dir = paths.cwd.join("forge/_runtime");
        if let Some(cache) =
            forge_core::pure::model_resolution::quota::QuotaCache::read_from_file(&runtime_dir)
            && forge_core::pure::model_resolution::quota::are_all_quotas_exhausted(&cache.quotas)
        {
            let reset_str = cache
                .next_earliest_reset
                .map(|e| e.to_string())
                .or_else(|| {
                    cache
                        .quotas
                        .iter()
                        .filter_map(|q| q.reset_time.clone())
                        .min()
                })
                .unwrap_or_else(|| "unknown".to_string());
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] All model quota categories are exhausted (0% remaining). Earliest reset timestamp: {}. Halting cleanly without prompt.",
                timestamp(),
                paths.global_id,
                reset_str
            ));
            return Ok(WorkerResult::Shutdown);
        }

        if forge_core::pure::model_resolution::PersonaMatrix::read_from_file(&runtime_dir).is_none()
        {
            let provider =
                crate::commands::work::worker::executor::CLIProvider::discover_from_root(paths.cwd);
            let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
            let _ = crate::commands::work::worker::errors::reclassify_with_notification(
                &runtime_dir,
                provider.bin_path(),
                &quota_provider,
                &tx,
            );
        }

        if !prompted {
            if !prompt_user_to_spawn(&paths, &current_task, &role, &mut line_reader, &tx)? {
                return Ok(WorkerResult::UserDeclined);
            }
            prompted = true;
        }

        ws_manager.provision_workspace(&global_id)?;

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

        // Check if task completed audit (REVIEW_PENDING) and auto-advance to REVIEW for Chief
        if let Ok(pulse_after) = TaskPulse::read(paths.cwd, &global_id)
            && let Some(c) = &pulse_after.context
            && c.phase == registry::PulsePhase::ReviewPending
        {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Audit completed. Transitioning to REVIEW for Chief.",
                timestamp(),
                paths.global_id
            ));
            let _ = registry::transition_task(
                paths.task_path,
                current_task.status,
                TaskStatus::Review,
                Some(AgentRole::Governor),
                Some(paths.global_id),
                Some(registry::PulsePhase::Review),
            );
        }

        if !is_task_active(
            &registry::read_task(paths.task_path)?,
            &TaskPulse::read(paths.cwd, &global_id)?,
        ) {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Task execution complete.",
                timestamp(),
                paths.global_id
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
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] {} pulse START",
        timestamp(),
        ctx.paths.global_id,
        ctx.role.to_string().to_uppercase()
    ));
    tokio::task::yield_now().await;

    let pulse_timeout = if ctx.role == AgentRole::Inspector || ctx.role == AgentRole::Auditor {
        Some(120)
    } else {
        None
    };

    let extra_instruction =
        if ctx.task.status == TaskStatus::InProgress && ctx.role == AgentRole::Smith {
            crate::commands::work::worker::errors::analyze_failure_patterns(
                ctx.paths.cwd,
                ctx.global_id,
            )?
        } else {
            None
        };

    let mut config = SpawnConfig::new(ctx.paths.cwd, ctx.paths.workspace_path, ctx.persona);
    config.task_id = Some(ctx.paths.task_id);
    config.global_id = Some(ctx.global_id);
    config.specification_id = Some(ctx.spec_id);
    config.blueprint_id = Some(&ctx.task.blueprint);
    config.extra_instruction = extra_instruction.as_deref();
    config.timeout_minutes = pulse_timeout;

    spawn_agent(ctx.executor, config, ctx.shutdown_rx.clone()).await?;

    let updated_task = registry::read_task(ctx.paths.task_path)?;
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    // RE-13 / S0015: Strict Post-Flight Hygiene validation.
    // If the executed agent role was NOT Smith, the workspace MUST remain clean (sanitary) after execution.
    // This prevents non-implementation agents (Foreman, Inspector, Auditor) from modifying code.
    if ctx.role != AgentRole::Smith {
        let ws_manager = WorkspaceManager::new(ctx.paths.workspace_path);
        if ws_manager.is_inside_work_tree() && !ws_manager.is_sanitary()? {
            anyhow::bail!(
                "Hygiene Violation: Agent role {:?} modified files in the workspace (only Smith is authorized to modify code).",
                ctx.role
            );
        }
    }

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
            Ok(()) => {}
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
        }
        anyhow::bail!(
            "Pulse finished but baton was not passed (Task remains READY). This often indicates an agent crash or network failure immediately after work completion. Check agent logs for a 'PASS' verdict; the Governor will attempt Ghost Pass recovery if found."
        );
    }

    let current_status = registry::read_task(ctx.paths.task_path)?.status;
    if current_status != ctx.task.status {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task status changed: {} -> {}",
            timestamp(),
            ctx.paths.global_id,
            ctx.task.status,
            current_status
        ));
    }

    Ok(())
}
