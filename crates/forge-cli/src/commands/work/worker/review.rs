use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    TaskPulsePaths, handle_task_error, spawn_agent, sync_status_from_workspace,
};
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

pub async fn process_review_task(
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let ws_manager = WorkspaceManager::new(cwd.clone());
    let workspace_path = ws_manager.provision_workspace(&task.id)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        task_path: &task_path,
        workspace_path: &workspace_path,
    };

    let mut agents_run = 0;
    const MAX_AGENTS_PER_PULSE: u32 = 5;

    loop {
        if agents_run >= MAX_AGENTS_PER_PULSE {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Max agent threshold reached ({}) for this review pulse. Yielding.",
                timestamp(),
                paths.task_id,
                MAX_AGENTS_PER_PULSE
            ));
            break;
        }

        let current_task = registry::read_task(paths.task_path)?;
        if current_task.status != TaskStatus::Review {
            break;
        }

        if let Err(e) = try_process_review_task(paths, &current_task, &tx).await {
            handle_task_error(paths, e, &tx, "chief", TaskStatus::Review).await?;
            break;
        }

        agents_run += 1;

        // Check if baton was passed to next reviewer
        let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
        if pulse
            .context
            .as_ref()
            .and_then(|c| c.assigned_role)
            .is_none()
        {
            break;
        }
    }

    Ok(())
}

async fn try_process_review_task(
    paths: TaskPulsePaths<'_>,
    _task: &registry::Task,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        paths.task_id
    ));

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    pulse.write(paths.cwd, paths.task_id)?;

    spawn_agent(
        paths.cwd,
        paths.workspace_path,
        paths.task_id,
        "chief",
        None,
        None,
        false,
    )
    .await?;

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Synchronizing task state from workspace...",
        timestamp(),
        paths.task_id
    ));
    sync_status_from_workspace(paths.cwd, paths.workspace_path, paths.task_path)?;

    let updated_task = registry::read_task(paths.task_path)?;

    if updated_task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review pulse. Moving to DEAD-LETTER.",
            timestamp(),
            paths.task_id
        ));
        let mut t = updated_task.clone();
        t.status = TaskStatus::DeadLetter;
        registry::write_task(paths.task_path, &t)?;
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {})",
            timestamp(),
            paths.task_id,
            updated_task.status
        ));

        if updated_task.status == TaskStatus::Review {
            anyhow::bail!(
                "Review pulse finished but baton was not passed (Task remains in REVIEW)."
            );
        }
    }

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    pulse.write(paths.cwd, paths.task_id)?;

    Ok(())
}
