use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error, spawn_agent,
};
use anyhow::Result;
use forge_core::registry::{self, TaskStatus};
use std::path::PathBuf;

pub async fn process_approved_task(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    process_approved_task_inner(
        executor,
        cwd,
        task.clone(),
        task_path,
        task.specification.clone(),
        tx,
        std::io::stdin(),
        shutdown_rx,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn process_approved_task_inner<R: std::io::Read>(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    specification_id: String,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    _reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);

    // Integrator works in the main repository context (cwd)
    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        global_id: &global_id,
        task_path: &task_path,
        workspace_path: &cwd,
    };

    let current_task = registry::read_task(paths.task_path)?;
    if current_task.status != TaskStatus::Approved {
        // RE-64: Active Reconciliation. If the pulse status (read_task) differs from the manifest status (Approved),
        // force a unified transition to sync the manifest and prevent infinite loops.
        let _ = registry::transition_task(
            paths.task_path,
            current_task.status,
            current_task.status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
            None,
        );
        return Ok(WorkerResult::Success);
    }

    let persona = "integrator";

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Integration pulse START",
        timestamp(),
        paths.global_id
    ));

    if let Err(e) = spawn_agent(
        executor,
        SpawnConfig {
            project_root: paths.cwd,
            workspace_path: paths.workspace_path,
            task_id: Some(paths.task_id),
            global_id: Some(paths.global_id),
            specification_id: Some(&specification_id),
            blueprint_id: Some(&task.blueprint),
            persona_name: persona,
            is_interactive: false,
            extra_instruction: None,
            timeout_minutes: Some(30), // Integration can take time (global tests)
            model: None,
            effort: None,
        },
        shutdown_rx.clone(),
    )
    .await
    {
        if e.to_string() == "Shutdown requested by user" {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Integration pulse aborted by user (CTRL-C).",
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

    let final_task = registry::read_task(paths.task_path)?;
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Integration pulse FINISHED (New Status: {})",
        timestamp(),
        paths.global_id,
        final_task.status
    ));

    // RE-19/RE-20: Ensure final integration logs are committed to the archive
    if final_task.status == TaskStatus::Completed {
        let root = forge_core::workspace::WorkspaceManager::find_forge_root_from(&cwd)
            .unwrap_or_else(|| cwd.clone());
        let archive_base = root.join("forge/archives").join(paths.global_id);
        if archive_base.exists() {
            let ws_manager = forge_core::workspace::WorkspaceManager::new(&root);
            let commit_msg = format!("chore({}): finalize task archive", paths.global_id);
            let relative_path = archive_base.strip_prefix(&root).unwrap_or(&archive_base);
            if let Err(e) = ws_manager.commit_file(relative_path, &commit_msg) {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Warning: Failed to commit finalized task archive: {}",
                    timestamp(),
                    paths.global_id,
                    e
                ));
            }
        }
    }

    Ok(WorkerResult::Success)
}
