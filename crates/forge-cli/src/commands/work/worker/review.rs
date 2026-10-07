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

pub async fn process_review_task(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
    skip_prompt: bool,
) -> Result<WorkerResult> {
    process_review_task_inner(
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
pub async fn process_review_task_inner<R: std::io::Read>(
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
        let current_task = registry::read_task(paths.task_path)?;
        let mut pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let status = pulse
            .context
            .as_ref()
            .and_then(|c| c.status)
            .unwrap_or(current_task.status);

        // Terminate if task is no longer in REVIEW status
        // OR if the phase has reached PROPOSED (Chief finished)
        if status != TaskStatus::Review
            || pulse
                .context
                .as_ref()
                .is_some_and(|c| c.phase == PulsePhase::Proposed)
        {
            // RE-64: Active Reconciliation. If the pulse status differs from the manifest status (Review),
            // force a unified transition to sync the manifest and prevent infinite loops.
            if status != TaskStatus::Review {
                let _ = registry::transition_task(
                    paths.task_path,
                    status,
                    status,
                    Some(registry::AgentRole::Governor),
                    Some(paths.global_id),
                    None,
                );
            }
            return Ok(WorkerResult::Success);
        }

        // RE-64: Phase Reconciliation. If in REVIEW status but NOT in a review-related phase,
        // force a transition to REVIEW_PENDING to boot the task.
        let current_phase = pulse.context.as_ref().map(|c| c.phase).unwrap_or_default();
        if !matches!(
            current_phase,
            PulsePhase::ReviewPending | PulsePhase::Review | PulsePhase::Proposed
        ) {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] RECONCILIATION: Repairing pulse phase ({} -> REVIEW_PENDING) for status REVIEW.",
                timestamp(),
                paths.global_id,
                current_phase
            ));

            registry::transition_task(
                paths.task_path,
                TaskStatus::Review,
                TaskStatus::Review,
                Some(registry::AgentRole::Governor),
                Some(paths.global_id),
                Some(PulsePhase::ReviewPending),
            )?;
            // Re-read pulse after transition
            pulse = TaskPulse::read(paths.cwd, &global_id)?;
        }

        let role = pulse.context.as_ref().map(|c| c.phase.active_role());

        // If in REVIEW status but no role assigned, default to FOREMAN for coordination
        let role = role.unwrap_or(AgentRole::Foreman);

        if !prompted {
            crate::commands::work::utils::flush_stdin();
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
            prompted = true;
        }

        ws_manager.provision_workspace(&global_id)?;

        // Enforce Stop-the-Line mandate (RE-41, S0012 2.1) via unified escalation check
        let ctx = TaskProcessingContext {
            executor,
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona: &role.to_string().to_lowercase(),
            global_id: &global_id,
            spec_id: &specification_id,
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
            spec_id: &specification_id,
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
            return handle_task_error(
                executor,
                paths,
                e,
                &tx,
                persona,
                current_task.status,
                shutdown_rx.clone(),
            )
            .await;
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
                .is_some_and(|c| c.phase == PulsePhase::Review)
        {
            if let Err(e) = registry::transition_task(
                paths.task_path,
                updated_task.status,
                registry::TaskStatus::Proposed,
                Some(AgentRole::Chief),
                Some(&global_id),
                None,
            ) {
                if matches!(
                    e.downcast_ref::<registry::TransitionError>(),
                    Some(registry::TransitionError::HygieneViolation { .. })
                ) {
                    let _ = tx.send(format!(
                        "[{}] [GOVERNOR] [{}] ⚠ PROTOCOL VIOLATION: Chief attempted to propose task with uncommitted changes. Transitioning to STUCK.",
                        timestamp(),
                        paths.global_id
                    ));

                    registry::transition_task(
                        paths.task_path,
                        updated_task.status,
                        TaskStatus::Stuck,
                        Some(registry::AgentRole::Governor),
                        Some(&global_id),
                        None,
                    )?;
                    return Ok(WorkerResult::SoftFailure);
                }
                return Err(e);
            }

            // Transition pulse phase to PROPOSED as well if still in Review
            if let Ok(p) = registry::TaskPulse::read(paths.cwd, &global_id)
                && p.context
                    .as_ref()
                    .is_some_and(|c| c.phase == PulsePhase::Review)
            {
                registry::TaskPulse::transition_phase(
                    paths.cwd,
                    &global_id,
                    PulsePhase::Review,
                    PulsePhase::Proposed,
                    Some(AgentRole::Chief),
                )?;
            }
        }
        // Check if baton exists for next agent
        if next_role.is_none() {
            return Ok(WorkerResult::Success);
        }
    }
}

pub(crate) struct TaskProcessingContext<'a, E: AgentExecutor> {
    pub(crate) executor: &'a E,
    pub(crate) paths: TaskPulsePaths<'a>,
    pub(crate) task: &'a registry::Task,
    pub(crate) tx: &'a tokio::sync::mpsc::UnboundedSender<String>,
    pub(crate) role: AgentRole,
    pub(crate) persona: &'a str,
    pub(crate) global_id: &'a str,
    pub(crate) spec_id: &'a str,
    pub(crate) shutdown_rx: tokio::sync::watch::Receiver<bool>,
}

pub(crate) async fn try_process_review_task<E: AgentExecutor>(
    ctx: TaskProcessingContext<'_, E>,
) -> Result<()> {
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        ctx.paths.global_id
    ));
    tokio::task::yield_now().await;

    let mut config = SpawnConfig::new(ctx.paths.cwd, ctx.paths.workspace_path, ctx.persona);
    config.task_id = Some(ctx.paths.task_id);
    config.global_id = Some(ctx.global_id);
    config.specification_id = Some(ctx.spec_id);
    config.blueprint_id = Some(&ctx.task.blueprint);
    config.timeout_minutes = Some(120);

    spawn_agent(ctx.executor, config, ctx.shutdown_rx.clone()).await?;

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

pub(crate) async fn check_escalation<E: AgentExecutor>(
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

    // 2. DEAD-LETTER or REVIEW-DEBT: Check for excessive rework (rework_count >= 5)
    if let Some(context) = updated_pulse
        .context
        .as_ref()
        .filter(|c| c.rework_count >= 5)
    {
        let findings = registry::TaskPulse::read_findings(ctx.paths.cwd, ctx.global_id)?;
        if forge_core::pure::error_classification::should_convert_rework_to_debt(&findings) {
            let _ = ctx.tx.send(format!(
                "[{}] [GOVERNOR] [{}] Rework count reached {}, but findings are pure hardening nitpicks. Converting to RECORDED REVIEW DEBT.",
                timestamp(),
                ctx.paths.global_id,
                context.rework_count
            ));
            let _ = registry::TaskPulse::append_finding(
                ctx.paths.cwd,
                ctx.global_id,
                registry::pulse::FindingLogEntry {
                    timestamp_secs: crate::commands::work::utils::timestamp_secs(),
                    schema_version: forge_core::pure::migration::CURRENT_SCHEMA_VERSION,
                    agent: "GOVERNOR".to_string(),
                    entry_type: registry::pulse::FindingType::Checkpoint,
                    finding_class: Some(registry::pulse::FindingClass::VerificationHardening),
                    verdict: Some("REVIEW_DEBT_RECORDED".to_string()),
                    details: "Graduated review debt conversion: task completed with recorded hardening debt.".to_string(),
                    data: None,
                    extra: std::collections::BTreeMap::new(),
                },
            );
        } else {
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

        let mut config = SpawnConfig::new(ctx.paths.cwd, ctx.paths.workspace_path, "planner");
        config.task_id = Some(ctx.paths.task_id);
        config.global_id = Some(ctx.global_id);
        config.specification_id = Some(ctx.spec_id);
        config.blueprint_id = Some(&updated_task.blueprint);
        config.extra_instruction = Some(&instruction);

        let _ = spawn_agent(ctx.executor, config, ctx.shutdown_rx.clone()).await;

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
