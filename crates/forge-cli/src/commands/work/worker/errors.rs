use crate::commands::work::crisis::generate_crisis_dashboard;
use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{SpawnConfig, TaskPulsePaths, spawn_agent};
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};
use std::time::Duration;

/// Transient errors that should NOT increment failure_count.
/// These are infrastructure/quota issues, not implementation failures.
fn is_transient_error(error: &anyhow::Error) -> bool {
    let msg = error.to_string().to_lowercase();
    msg.contains("rate limit")
        || msg.contains("quota")
        || msg.contains("429")
        || msg.contains("gaxioserror")
        || msg.contains("terminalquotaerror")
        || msg.contains("quota_exhausted")
        || msg.contains("silence timeout")
        || msg.contains("hard timed out")
        || msg.contains("resource exhausted")
        || msg.contains("service unavailable")
        || msg.contains("503")
        || msg.contains("502")
}

/// Check the most recent agent log file in the workspace for transient error patterns.
/// The agent process exits with status 1 on quota errors, so the error string
/// passed to handle_task_error is just "exit status: 1" — we need to check the log.
fn log_contains_transient_error(project_root: &std::path::Path, global_id: &str) -> bool {
    let runtime_dir = project_root.join("forge/.runtime/tasks").join(global_id);
    if !runtime_dir.exists() {
        return false;
    }
    // Find the most recently modified agent log in the task runtime directory
    let most_recent = std::fs::read_dir(&runtime_dir).ok().and_then(|entries| {
        entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("log"))
            .max_by_key(|e| {
                e.metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH)
            })
    });

    if let Some(entry) = most_recent
        && let Ok(content) = std::fs::read_to_string(entry.path())
    {
        let lower = content.to_lowercase();
        return lower.contains("terminalquotaerror")
            || lower.contains("quota_exhausted")
            || lower.contains("you have exhausted your capacity")
            || lower.contains("rate limit")
            || lower.contains("resource exhausted");
    }
    false
}

pub async fn handle_task_error(
    paths: TaskPulsePaths<'_>,
    error: anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    agent_name: &str,
    fallback_status: TaskStatus,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let updated_task = registry::read_task(paths.task_path)?;
    let mut pulse = TaskPulse::read(paths.cwd, paths.global_id)?;

    let spec_id = paths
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
    let global_id = format!("{}-{}-{}", spec_id, updated_task.blueprint, updated_task.id);

    let transient =
        is_transient_error(&error) || log_contains_transient_error(paths.cwd, paths.global_id);

    // Record error in pulse state — only increment failure_count for real failures
    let mut context = pulse.context.unwrap_or_default();
    if !transient {
        context.failure_count += 1;
    }
    context.extra.insert("last_error".to_string(), serde_json::to_value(registry::ErrorContext {
        agent: agent_name.to_string(),
        message: error.to_string(),
        timestamp_secs: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        diagnostic_data: None,
        retry_count: 0,
        ..Default::default()
    }).unwrap());

    let failure_count = context.failure_count;
    pulse.context = Some(context);
    pulse.write(paths.cwd, &global_id)?;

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

    let final_status = if failure_count >= 3 {
        // RE-38: Crisis Escalation
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] FAILURE THRESHOLD REACHED ({}). Moving to STUCK.",
            timestamp(),
            paths.global_id,
            error
        ));

        // Generate Crisis Dashboard
        if let Err(e) = generate_crisis_dashboard(
            paths.cwd,
            paths.workspace_path,
            &updated_task,
            &pulse,
            paths.global_id,
        ) {
            eprintln!("Warning: Failed to generate crisis dashboard: {}", e);
        }

        // Crisis Escalation Pass: Spawn Planner
        let instruction = format!(
            "TASK STUCK: Task {} reached failure threshold (3). Manual intervention or blueprint revision required. Error: {}",
            paths.global_id, error
        );

        let _ = spawn_agent(
            paths.cwd,
            SpawnConfig {
                workspace_path: paths.workspace_path,
                task_id: paths.global_id,
                global_id: &global_id,
                specification_id: spec_id,
                blueprint_id: &updated_task.blueprint,
                persona_name: "planner",
                extra_instruction: Some(&instruction),
                timeout_minutes: None,
                task_path: Some(paths.task_path),
                blueprint_path: paths.blueprint_path,
                specification_path: paths.specification_path,
                vision_path: paths.vision_path,
            },
            shutdown_rx,
        )
        .await;
        TaskStatus::Stuck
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
    };

    pulse.write(paths.cwd, &global_id)?;

    registry::transition_task(
        paths.task_path,
        updated_task.status,
        final_status,
        Some(registry::AgentRole::Governor),
        Some(paths.global_id),
    )?;
    Ok(())
}
