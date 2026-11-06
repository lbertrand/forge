use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, TaskPulsePaths, WorkerResult};
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};

pub(crate) use super::error_helpers::{
    handle_quota_exhaustion_invalidation, is_quota_exhaustion_or_rate_limit,
};
pub use super::error_helpers::{invalidate_persona_matrix, reclassify_with_notification};

/// Fatal quota errors that should halt the swarm immediately (RE-45), but not penalize the task.
fn is_fatal_quota_error(error: &anyhow::Error) -> bool {
    forge_core::pure::error_classification::is_fatal_quota_error(&error.to_string().to_lowercase())
}

/// Transient errors that should NOT increment failure_count.
/// These are infrastructure/quota issues, not implementation failures.
fn is_transient_error(error: &anyhow::Error) -> bool {
    forge_core::pure::error_classification::is_transient_error(&error.to_string().to_lowercase())
}

fn handle_ghost_pass(
    pulse: &mut TaskPulse,
    paths: &TaskPulsePaths<'_>,
    agent_name: &str,
    error: &anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<WorkerResult> {
    let context = pulse.context.take().unwrap_or_default();
    let execution_phase = map_agent_to_phase(agent_name);
    let phase_advanced =
        context.phase != execution_phase && context.phase != forge_core::registry::PulsePhase::Idle;

    if !phase_advanced {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] GHOST PASS DETECTED: Agent {} recorded PASS but reported an error during handoff (Error: {}). Preserving phase {} for recovery.",
            timestamp(), paths.global_id, agent_name, error, context.phase
        ));
        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;
        Ok(WorkerResult::SoftFailure)
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] GHOST PASS DETECTED: Agent {} recorded PASS and successfully transitioned phase to {} despite trailing error ({}).",
            timestamp(), paths.global_id, agent_name, context.phase, error
        ));
        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;
        Ok(WorkerResult::Success)
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_fatal_quota(
    pulse: &mut TaskPulse,
    paths: &TaskPulsePaths<'_>,
    updated_task: &forge_core::registry::Task,
    fallback_status: TaskStatus,
    phase_advanced: bool,
    agent_name: &str,
    error: &anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<WorkerResult> {
    let _ = handle_quota_exhaustion_invalidation(paths, agent_name, error, tx);
    let mut context = pulse.context.take().unwrap_or_default();
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Terminal capacity error: {} — halting cleanly to wait for quota reset.",
        timestamp(), paths.global_id, error
    ));

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Preserving pulse phase: {}",
        timestamp(),
        paths.global_id,
        context.phase
    ));

    pulse.context = Some(context.clone());
    pulse.write(paths.cwd, paths.global_id)?;

    if !phase_advanced
        && updated_task.status != fallback_status
        && forge_core::pure::task_machine::TaskMachine::is_transition_legal(
            updated_task.status,
            fallback_status,
            Some(registry::AgentRole::Governor),
        )
    {
        if fallback_status == TaskStatus::Ready {
            context.phase = forge_core::registry::PulsePhase::Idle;
            pulse.context = Some(context);
            pulse.write(paths.cwd, paths.global_id)?;
        }
        registry::transition_task(
            paths.task_path,
            updated_task.status,
            fallback_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
            None,
        )?;
    }
    Ok(WorkerResult::Shutdown)
}

#[allow(clippy::too_many_arguments)]
fn handle_transient_error(
    pulse: &mut TaskPulse,
    paths: &TaskPulsePaths<'_>,
    updated_task: &forge_core::registry::Task,
    fallback_status: TaskStatus,
    phase_advanced: bool,
    failure_count: u32,
    agent_name: &str,
    error: &anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<WorkerResult> {
    let mut context = pulse.context.take().unwrap_or_default();
    let all_exhausted = if is_quota_exhaustion_or_rate_limit(error) {
        handle_quota_exhaustion_invalidation(paths, agent_name, error, tx)?
    } else {
        false
    };

    if all_exhausted {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Preserving pulse phase: {}",
            timestamp(),
            paths.global_id,
            context.phase
        ));
        pulse.context = Some(context.clone());
        pulse.write(paths.cwd, paths.global_id)?;

        if !phase_advanced
            && updated_task.status != fallback_status
            && forge_core::pure::task_machine::TaskMachine::is_transition_legal(
                updated_task.status,
                fallback_status,
                Some(registry::AgentRole::Governor),
            )
        {
            if fallback_status == TaskStatus::Ready {
                context.phase = forge_core::registry::PulsePhase::Idle;
                pulse.context = Some(context.clone());
                pulse.write(paths.cwd, paths.global_id)?;
            }
            let _ = registry::transition_task(
                paths.task_path,
                updated_task.status,
                fallback_status,
                Some(registry::AgentRole::Governor),
                Some(paths.global_id),
                None,
            );
        }
        return Ok(WorkerResult::Shutdown);
    }

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Transient error: {} — task returning to {} (Failure #{}).",
        timestamp(),
        paths.global_id,
        error,
        fallback_status,
        failure_count
    ));

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Preserving pulse phase: {}",
        timestamp(),
        paths.global_id,
        context.phase
    ));

    pulse.context = Some(context.clone());
    pulse.write(paths.cwd, paths.global_id)?;

    if !phase_advanced
        && updated_task.status != fallback_status
        && forge_core::pure::task_machine::TaskMachine::is_transition_legal(
            updated_task.status,
            fallback_status,
            Some(registry::AgentRole::Governor),
        )
    {
        if fallback_status == TaskStatus::Ready {
            context.phase = forge_core::registry::PulsePhase::Idle;
            pulse.context = Some(context);
            pulse.write(paths.cwd, paths.global_id)?;
        }
        if let Err(e) = registry::transition_task(
            paths.task_path,
            updated_task.status,
            fallback_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
            None,
        ) {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Warning: Could not rollback status ({} -> {}): {}",
                timestamp(),
                paths.global_id,
                updated_task.status,
                fallback_status,
                e
            ));
        }
    }
    Ok(WorkerResult::SoftFailure)
}

fn determine_final_status(
    paths: &TaskPulsePaths<'_>,
    fallback_status: TaskStatus,
    failure_count: u32,
    rework_count: u32,
    ghost_pass: bool,
    error: &anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> TaskStatus {
    if rework_count >= 5 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] REWORK THRESHOLD REACHED ({}). Moving to DEAD-LETTER.",
            timestamp(),
            paths.global_id,
            rework_count
        ));
        TaskStatus::DeadLetter
    } else if failure_count >= 3 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] FAILURE THRESHOLD REACHED ({}). Moving to STUCK.",
            timestamp(),
            paths.global_id,
            error
        ));
        if let Ok(crisis) = registry::read_crisis(paths.cwd, paths.global_id) {
            eprintln!(
                "{}",
                console::style(format!(
                    "CRISIS DETECTED for {}: {:?}",
                    paths.global_id, crisis
                ))
                .red()
                .bold()
            );
        }
        TaskStatus::Stuck
    } else {
        if ghost_pass {
            fallback_status
        } else {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Agent Error: {}. Task returning to {} (Failure #{}).",
                timestamp(),
                paths.global_id,
                error,
                fallback_status,
                failure_count
            ));
            fallback_status
        }
    }
}

pub(crate) fn map_agent_to_phase(agent_name: &str) -> forge_core::registry::PulsePhase {
    match agent_name.to_lowercase().as_str() {
        "smith" => forge_core::registry::PulsePhase::Implementation,
        "inspector" => forge_core::registry::PulsePhase::Inspection,
        "auditor" => forge_core::registry::PulsePhase::Audit,
        "chief" => forge_core::registry::PulsePhase::Review,
        _ => forge_core::registry::PulsePhase::Idle,
    }
}

fn update_error_context(
    mut context: forge_core::registry::PulseContext,
    agent_name: &str,
    error: &anyhow::Error,
    transient: bool,
    fatal_quota: bool,
) -> forge_core::registry::PulseContext {
    if !transient && !fatal_quota {
        context.failure_count += 1;
    }

    context.extra.insert(
        "last_error".to_string(),
        serde_json::to_value(registry::ErrorContext {
            agent: agent_name.to_string(),
            message: error.to_string(),
            timestamp_secs: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            diagnostic_data: None,
            retry_count: 0,
            ..Default::default()
        })
        .unwrap_or(serde_json::Value::Null),
    );
    context
}

#[allow(clippy::too_many_arguments)]
fn handle_standard_failure(
    pulse: &mut TaskPulse,
    paths: &TaskPulsePaths<'_>,
    updated_task: &registry::Task,
    fallback_status: TaskStatus,
    failure_count: u32,
    rework_count: u32,
    ghost_pass: bool,
    error: &anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<WorkerResult> {
    let final_status = determine_final_status(
        paths,
        fallback_status,
        failure_count,
        rework_count,
        ghost_pass,
        error,
        tx,
    );

    pulse.write(paths.cwd, paths.global_id)?;

    if updated_task.status != final_status
        && forge_core::pure::task_machine::TaskMachine::is_transition_legal(
            updated_task.status,
            final_status,
            Some(registry::AgentRole::Governor),
        )
        && let Err(e) = registry::transition_task(
            paths.task_path,
            updated_task.status,
            final_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
            None,
        )
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Warning: Could not transition status ({} -> {}): {}",
            timestamp(),
            paths.global_id,
            updated_task.status,
            final_status,
            e
        ));
    }
    Ok(WorkerResult::SoftFailure)
}

pub async fn handle_task_error(
    _executor: &impl AgentExecutor,
    paths: TaskPulsePaths<'_>,
    error: anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    agent_name: &str,
    fallback_status: TaskStatus,
    _shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let updated_task = registry::read_task(paths.task_path)?;
    if updated_task.status.is_terminal() {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task is in terminal state ({}). Ignoring subagent trailing error: {}.",
            timestamp(),
            paths.global_id,
            updated_task.status,
            error
        ));

        // Finalize task archive even on unclean exit (RE-19/RE-20)
        let archive_base = paths.cwd.join("forge/archives").join(paths.global_id);
        if archive_base.exists() {
            let ws_manager = forge_core::workspace::WorkspaceManager::new(paths.cwd);
            let commit_msg = format!("chore({}): finalize task archive", paths.global_id);
            let relative_path = archive_base
                .strip_prefix(paths.cwd)
                .unwrap_or(&archive_base);
            if let Err(e) = ws_manager.commit_file(relative_path, &commit_msg) {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Warning: Failed to commit finalized task archive on recovery: {}",
                    timestamp(),
                    paths.global_id,
                    e
                ));
            }
        }
        return Ok(WorkerResult::Success);
    }

    if updated_task.status == TaskStatus::Proposed {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task is already PROPOSED. Ignoring trailing subagent error: {}.",
            timestamp(),
            paths.global_id,
            error
        ));
        return Ok(WorkerResult::Success);
    }

    let mut pulse = TaskPulse::read(paths.cwd, paths.global_id)?;

    // Propagate all findings to pulse evidence for traceability (RE-10)
    // This ensures that even if an agent crashes, we keep its findings.
    let findings = registry::TaskPulse::read_findings(paths.cwd, paths.global_id)?;
    crate::commands::work::worker::propagate_findings(&mut pulse, findings.clone());

    // Ghost Pass Detection (S0015 Hardening)
    let ghost_pass = findings
        .iter()
        .rev()
        .find(|f| f.entry_type == registry::pulse::FindingType::Verdict)
        .is_some_and(|f| {
            f.agent.eq_ignore_ascii_case(agent_name) && f.verdict.as_deref() == Some("PASS")
        });

    if ghost_pass {
        return handle_ghost_pass(&mut pulse, &paths, agent_name, &error, tx);
    }

    let transient = is_transient_error(&error);
    let fatal_quota = is_fatal_quota_error(&error);

    // Record error in pulse state — only increment failure_count for real failures
    let context = pulse.context.take().unwrap_or_default();
    let updated_context = update_error_context(context, agent_name, &error, transient, fatal_quota);

    let failure_count = updated_context.failure_count;
    let rework_count = updated_context.rework_count;

    let execution_phase = map_agent_to_phase(agent_name);
    let phase_advanced = updated_context.phase != execution_phase
        && updated_context.phase != forge_core::registry::PulsePhase::Idle;

    pulse.context = Some(updated_context);

    if fatal_quota {
        return handle_fatal_quota(
            &mut pulse,
            &paths,
            &updated_task,
            fallback_status,
            phase_advanced,
            agent_name,
            &error,
            tx,
        );
    }

    if transient {
        return handle_transient_error(
            &mut pulse,
            &paths,
            &updated_task,
            fallback_status,
            phase_advanced,
            failure_count,
            agent_name,
            &error,
            tx,
        );
    }

    handle_standard_failure(
        &mut pulse,
        &paths,
        &updated_task,
        fallback_status,
        failure_count,
        rework_count,
        ghost_pass,
        &error,
        tx,
    )
}

pub(crate) fn analyze_failure_patterns(
    project_root: &std::path::Path,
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
