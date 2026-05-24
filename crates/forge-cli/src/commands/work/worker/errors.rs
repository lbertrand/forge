use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, TaskPulsePaths};
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};

fn contains_status_code(msg: &str, code: &str) -> bool {
    let mut start = 0;
    while let Some(idx) = msg[start..].find(code) {
        let abs_idx = start + idx;
        let pre_char = if abs_idx > 0 {
            msg.as_bytes().get(abs_idx - 1).copied()
        } else {
            None
        };
        let post_char = msg.as_bytes().get(abs_idx + code.len()).copied();

        let pre_is_digit = pre_char.map(|b| b.is_ascii_digit()).unwrap_or(false);
        let post_is_digit = post_char.map(|b| b.is_ascii_digit()).unwrap_or(false);

        if !pre_is_digit && !post_is_digit {
            return true;
        }
        start = abs_idx + 1;
    }
    false
}

/// Transient errors that should NOT increment failure_count.
/// These are infrastructure/quota issues, not implementation failures.
fn is_transient_error(error: &anyhow::Error) -> bool {
    let msg = error.to_string().to_lowercase();
    msg.contains("rate limit")
        || msg.contains("quota")
        || contains_status_code(&msg, "429")
        || msg.contains("gaxioserror")
        || msg.contains("terminalquotaerror")
        || msg.contains("quota_exhausted")
        || msg.contains("silence timeout")
        || msg.contains("hard timed out")
        || msg.contains("resource exhausted")
        || msg.contains("service unavailable")
        || contains_status_code(&msg, "503")
        || contains_status_code(&msg, "502")
        || msg.contains("econnreset")
        || msg.contains("connection reset by peer")
}

pub async fn handle_task_error(
    _executor: &impl AgentExecutor,
    paths: TaskPulsePaths<'_>,
    error: anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    agent_name: &str,
    fallback_status: TaskStatus,
    _shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let updated_task = registry::read_task(paths.task_path)?;
    let mut pulse = TaskPulse::read(paths.cwd, paths.global_id)?;

    let _spec_id = paths
        .specification_path
        .and_then(|p| {
            let stem = p.file_stem()?.to_str()?;
            if stem == "specification" {
                p.parent()?.file_name()?.to_str()
            } else {
                Some(stem.split('_').next().unwrap_or(stem))
            }
        })
        .unwrap_or("UNKNOWN");
    let transient = is_transient_error(&error);

    // Propagate all findings to pulse evidence for traceability (RE-10)
    // This ensures that even if an agent crashes, we keep its findings.
    let findings = registry::TaskPulse::read_findings(paths.cwd, paths.global_id)?;
    crate::commands::work::worker::propagate_findings(&mut pulse, findings);

    // Ghost Pass Detection (S0015 Hardening)
    // If the agent actually finished and recorded a PASS verdict but crashed before handoff,
    // we don't count it as a failure.
    let ghost_pass = registry::TaskPulse::read_findings(paths.cwd, paths.global_id)?
        .iter()
        .rev()
        .find(|f| f.entry_type == registry::pulse::FindingType::Verdict)
        .map(|f| f.verdict.as_deref() == Some("PASS"))
        .unwrap_or(false);

    // Record error in pulse state — only increment failure_count for real failures
    let mut context = pulse.context.take().unwrap_or_default();
    if !transient && !ghost_pass {
        context.failure_count += 1;
    }

    if ghost_pass {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] GHOST PASS DETECTED: Agent recorded PASS but crashed during handoff. Resetting pulse to IDLE for recovery.",
            timestamp(), paths.global_id
        ));
        context.phase = forge_core::registry::PulsePhase::Idle;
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
    pulse.context = Some(context);
    pulse.write(paths.cwd, paths.global_id)?;

    if transient {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] API limit or transient error reached — stopping facility cleanly instead of retrying.",
            timestamp(), paths.global_id
        ));
        // Return error to propagate shutdown up to the Governor loop
        return Err(anyhow::anyhow!(
            "API limit or transient error reached — facility stopped. Restart forge work when ready."
        ));
    }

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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::work::worker::executor::MockExecutor;
    use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
    use tempfile::tempdir;
    use tokio::sync::mpsc;
    use tokio::sync::watch;

    #[tokio::test]
    async fn test_handle_task_error_transient() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 0,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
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

        let err = anyhow::anyhow!("Connection reset by peer (ECONNRESET)");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("API limit or transient error reached")
        );

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(final_pulse.context.unwrap().failure_count, 0);

        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("API limit or transient error reached"));
    }

    #[tokio::test]
    async fn test_handle_task_error_econnreset() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 1,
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

        // Standard ECONNRESET message
        let err = anyhow::anyhow!("stream error: ec=1 message=\"ECONNRESET\"");
        let _ = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await;

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        // Failure count should NOT increment (remain 1)
        assert_eq!(final_pulse.context.unwrap().failure_count, 1);
    }

    #[tokio::test]
    async fn test_handle_task_error_rework_escalation() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                rework_count: 5,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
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

        handle_task_error(
            &executor,
            paths,
            anyhow::anyhow!("Failure during rework"),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("REWORK THRESHOLD REACHED"));
    }

    #[tokio::test]
    async fn test_handle_task_error_failure_escalation() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 2, // Next failure will reach 3
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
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

        handle_task_error(
            &executor,
            paths,
            anyhow::anyhow!("Third failure"),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("FAILURE THRESHOLD REACHED"));

        // Verify planner was NOT spawned (call_count should be 0) - handled by loop now
        assert_eq!(
            executor
                .call_count
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn test_handle_task_error_findings_propagation() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        // Write findings to log
        let findings_log_dir = cwd.join("forge/.runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&findings_log_dir).unwrap();
        let findings_log_path = findings_log_dir.join("findings.log");
        let finding = registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            agent: "smith".to_string(),
            entry_type: registry::pulse::FindingType::Verdict,
            verdict: None,
            details: "Crashed but saved this".to_string(),
            data: None,
            extra: Default::default(),
        };
        std::fs::write(
            &findings_log_path,
            serde_json::to_string(&finding).unwrap() + "\n",
        )
        .unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 0,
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

        handle_task_error(
            &executor,
            paths,
            anyhow::anyhow!("Fatal crash"),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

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

        // Should contain the finding
        assert_eq!(evidence.len(), 1);
        assert!(
            evidence[0]
                .get("details")
                .unwrap()
                .as_str()
                .unwrap()
                .contains("Crashed but saved this")
        );
    }
}
