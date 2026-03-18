use crate::commands::work::crisis::generate_crisis_dashboard;
use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{SpawnConfig, TaskPulsePaths, spawn_agent};
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};
use std::time::SystemTime;

pub async fn handle_task_error(
    paths: TaskPulsePaths<'_>,
    error: anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    agent_name: &str,
    fallback_status: TaskStatus,
) -> Result<()> {
    let mut updated_task = match registry::read_task(paths.task_path) {
        Ok(t) => t,
        Err(_) => return Err(error),
    };

    let mut pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    let mut context = pulse.context.clone().unwrap_or_default();
    let mut last_error = context.last_error.clone().unwrap_or_default();
    last_error.agent = agent_name.to_string();
    last_error.message = error.to_string();
    last_error.retry_count += 1;
    last_error.timestamp_secs = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let failure_count = last_error.retry_count;
    context.last_error = Some(last_error);
    context.failure_count = failure_count;
    pulse.context = Some(context);

    if failure_count >= 3 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task has failed {} times. Moving to STUCK.",
            timestamp(),
            paths.task_id,
            failure_count
        ));
        updated_task.status = TaskStatus::Stuck;

        if let (true, Ok(dashboard_path)) = (
            paths.workspace_path.exists(),
            generate_crisis_dashboard(paths.cwd, paths.workspace_path, &updated_task, &pulse),
        ) {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Crisis Dashboard generated at {}",
                timestamp(),
                paths.task_id,
                dashboard_path.display()
            ));
            let instruction = format!(
                "CRISIS DIALOGUE: Task {} is STUCK. Review the Crisis Dashboard at {} and perform a Downward Planning Pass.",
                paths.task_id,
                dashboard_path.display()
            );
            let _ = spawn_agent(
                paths.cwd,
                SpawnConfig {
                    workspace_path: paths.workspace_path,
                    task_id: paths.task_id,
                    persona_name: "planner",
                    extra_instruction: Some(&instruction),
                    timeout_minutes: None,
                    task_path: Some(paths.task_path),
                    blueprint_path: Some(paths.blueprint_path),
                },
            )
            .await;
        }
    } else {
        updated_task.status = fallback_status;
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] IMPLEMENTATION ERROR: {}. Retrying (Attempt {}/3)",
            timestamp(),
            paths.task_id,
            error,
            failure_count
        ));
    }

    registry::write_task(paths.task_path, &updated_task)?;
    pulse.write(paths.cwd, paths.task_id)?;
    Ok(())
}
