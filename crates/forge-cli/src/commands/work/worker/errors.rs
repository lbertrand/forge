use crate::commands::work::utils::{contains_status_code, timestamp};
use crate::commands::work::worker::{AgentExecutor, TaskPulsePaths, WorkerResult};
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};

/// Fatal quota errors that should halt the swarm immediately (RE-45), but not penalize the task.
fn is_fatal_quota_error(error: &anyhow::Error) -> bool {
    let msg = error.to_string().to_lowercase();
    msg.contains("terminalquotaerror")
        || msg.contains("quota_exhausted")
        || msg.contains("quota exceeded")
        || msg.contains("individual quota reached")
        || msg.contains("resource exhausted")
        || msg.contains("resource_exhausted")
}

/// Transient errors that should NOT increment failure_count.
/// These are infrastructure/quota issues, not implementation failures.
fn is_transient_error(error: &anyhow::Error) -> bool {
    let msg = error.to_string().to_lowercase();
    msg.contains("rate limit")
        || msg.contains("quota")
        || contains_status_code(&msg, "429")
        || msg.contains("gaxioserror")
        || msg.contains("silence timeout")
        || msg.contains("hard timed out")
        || msg.contains("service unavailable")
        || contains_status_code(&msg, "503")
        || contains_status_code(&msg, "502")
        || msg.contains("econnreset")
        || msg.contains("connection reset by peer")
        || msg.contains("not logged into antigravity")
        || msg.contains("error getting token source")
        || msg.contains("failed to get oauth token")
}

/// Hard failures that should halt the swarm immediately (RE-45).
fn is_hard_failure(error: &anyhow::Error) -> bool {
    let _msg = error.to_string().to_lowercase();
    // Currently all previous hard failures (Auth) have been downgraded to transient
    // to allow for Ghost Pass recovery and retry-ability.
    false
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
    let mut pulse = TaskPulse::read(paths.cwd, paths.global_id)?;

    // Propagate all findings to pulse evidence for traceability (RE-10)
    // This ensures that even if an agent crashes, we keep its findings.
    let findings = registry::TaskPulse::read_findings(paths.cwd, paths.global_id)?;
    crate::commands::work::worker::propagate_findings(&mut pulse, findings.clone());

    // Ghost Pass Detection (S0015 Hardening)
    // If the agent actually finished and recorded a PASS verdict but crashed before handoff,
    // we don't count it as a failure.
    // RE-62: Ensure the verdict belongs to the CURRENT agent to avoid false positives from previous agents.
    let ghost_pass = findings
        .iter()
        .rev()
        .find(|f| f.entry_type == registry::pulse::FindingType::Verdict)
        .map(|f| f.agent == agent_name && f.verdict.as_deref() == Some("PASS"))
        .unwrap_or(false);

    if ghost_pass {
        let mut context = pulse.context.take().unwrap_or_default();
        let execution_phase = match agent_name.to_lowercase().as_str() {
            "smith" => forge_core::registry::PulsePhase::Implementation,
            "inspector" => forge_core::registry::PulsePhase::Inspection,
            "auditor" => forge_core::registry::PulsePhase::Audit,
            "chief" => forge_core::registry::PulsePhase::Review,
            _ => forge_core::registry::PulsePhase::Idle,
        };
        let phase_advanced = context.phase != execution_phase
            && context.phase != forge_core::registry::PulsePhase::Idle;

        if !phase_advanced {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] GHOST PASS DETECTED: Agent {} recorded PASS but reported an error during handoff (Error: {}). Resetting pulse to IDLE for recovery.",
                timestamp(), paths.global_id, agent_name, error
            ));
            context.phase = forge_core::registry::PulsePhase::Idle;
        } else {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] GHOST PASS DETECTED: Agent {} recorded PASS and successfully transitioned phase to {} despite trailing error ({}).",
                timestamp(), paths.global_id, agent_name, context.phase, error
            ));
        }
        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;
        return Ok(WorkerResult::SoftFailure);
    }

    if is_hard_failure(&error) {
        let _ = tx.send(format!(
            "\n[{}] [GOVERNOR] [{}] CRITICAL HARD FAILURE: {}\n[GOVERNOR] [SYSTEM] Halting swarm for human intervention (RE-45).\n",
            timestamp(),
            paths.global_id,
            error
        ));
        return Ok(WorkerResult::HardFailure);
    }

    let transient = is_transient_error(&error);
    let fatal_quota = is_fatal_quota_error(&error);

    // Record error in pulse state — only increment failure_count for real failures
    let mut context = pulse.context.take().unwrap_or_default();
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
                .unwrap()
                .as_secs(),
            diagnostic_data: None,
            retry_count: 0,
            ..Default::default()
        })
        .unwrap(),
    );

    let failure_count = context.failure_count;
    let rework_count = context.rework_count;

    let execution_phase = match agent_name.to_lowercase().as_str() {
        "smith" => forge_core::registry::PulsePhase::Implementation,
        "inspector" => forge_core::registry::PulsePhase::Inspection,
        "auditor" => forge_core::registry::PulsePhase::Audit,
        "chief" => forge_core::registry::PulsePhase::Review,
        _ => forge_core::registry::PulsePhase::Idle,
    };
    let phase_advanced =
        context.phase != execution_phase && context.phase != forge_core::registry::PulsePhase::Idle;

    if fatal_quota {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Terminal capacity error: {} — halting cleanly to wait for quota reset.",
            timestamp(), paths.global_id, error
        ));

        if !phase_advanced {
            // Reset phase to Idle to allow recovery when the swarm is restarted
            context.phase = forge_core::registry::PulsePhase::Idle;
        } else {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Preserving successfully transitioned phase: {}",
                timestamp(),
                paths.global_id,
                context.phase
            ));
        }

        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;

        registry::transition_task(
            paths.task_path,
            updated_task.status,
            fallback_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
            None,
        )?;
        return Ok(WorkerResult::Shutdown);
    }

    if transient {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Transient error: {} — task returning to {} (Failure #{}).",
            timestamp(),
            paths.global_id,
            error,
            fallback_status,
            failure_count
        ));

        if !phase_advanced {
            // Reset phase to Idle to allow recovery/retry (RE-62)
            context.phase = forge_core::registry::PulsePhase::Idle;
        } else {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Agent {} completed pulse phase successfully before transient error. Preserving phase: {}",
                timestamp(), paths.global_id, agent_name, context.phase
            ));
        }

        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;

        registry::transition_task(
            paths.task_path,
            updated_task.status,
            fallback_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
            None,
        )?;
        return Ok(WorkerResult::SoftFailure);
    }

    pulse.context = Some(context);
    pulse.write(paths.cwd, paths.global_id)?;

    let final_status = if rework_count >= 5 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] REWORK THRESHOLD REACHED ({}). Moving to DEAD-LETTER.",
            timestamp(),
            paths.global_id,
            rework_count
        ));
        TaskStatus::DeadLetter
    } else if failure_count >= 3 {
        // RE-38: Crisis Escalation
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] FAILURE THRESHOLD REACHED ({}). Moving to STUCK.",
            timestamp(),
            paths.global_id,
            error
        ));
        // RE-38: Crisis Escalation
        // Log Crisis Details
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

        // Crisis Escalation Pass: NO SILENT SPAWN (RE-54 violation removed).
        // Planner escalation is now handled exclusively by the Governor loop
        // which prompts the user for approval.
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
    };

    pulse.write(paths.cwd, paths.global_id)?;

    registry::transition_task(
        paths.task_path,
        updated_task.status,
        final_status,
        Some(registry::AgentRole::Governor),
        Some(paths.global_id),
        None,
    )?;
    Ok(WorkerResult::SoftFailure)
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
