mod dispatcher;
mod escalation;
mod promoter;
#[cfg(test)]
pub mod tests;

use crate::commands::merge::archival::perform_archival_sweep;
use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, RealExecutor, WorkerResult};
use anyhow::{Result, anyhow};
use dispatcher::Dispatcher;
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace_manager::WorkspaceManager;
use promoter::Promoter;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

pub(crate) struct TaskContext {
    pub(crate) task: registry::Task,
    pub(crate) path: PathBuf,
    pub(crate) blueprint_path: PathBuf,
    pub(crate) specification_path: PathBuf,
    pub(crate) vision_path: Option<PathBuf>,
    pub(crate) specification_id: String,
}

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    run_with_writer_inner(&RealExecutor, cwd, writer, std::io::stdin(), shutdown_rx).await
}

#[allow(clippy::too_many_arguments)]
pub async fn run_with_writer_inner<
    E: AgentExecutor,
    W: Write + Send + 'static,
    R: std::io::Read,
>(
    executor: &E,
    cwd: PathBuf,
    writer: &mut W,
    mut reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    if *shutdown_rx.borrow() {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Shutdown requested by user. Exiting.",
            timestamp()
        );
        return Ok(());
    }
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    }

    let manifest = registry::read_manifest(&manifest_path)?;

    // 1. Pre-flight Registry Consistency Check (RE-01)
    let sync_tool = forge_core::sync::SyncTool::new(&root);
    let sync_report = sync_tool.sync()?;
    if !sync_report.inconsistencies.is_empty() {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [ERROR] Registry inconsistencies detected. Aborting.",
            timestamp()
        );
        for inc in &sync_report.inconsistencies {
            let _ = writeln!(writer, "  ⚠ {}", inc);
        }
        return Err(anyhow!("Registry inconsistency audit failed."));
    }

    if !sync_report.ears_warnings.is_empty() {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [WARNING] EARS syntax warnings detected.",
            timestamp()
        );
        for warning in &sync_report.ears_warnings {
            let _ = writeln!(writer, "  ⚠ {}", warning);
        }
    }

    let mut all_tasks: HashMap<String, TaskContext> = HashMap::new();

    let vision_path_root = root.join("forge/registry/vision.md");
    let vision_path = Some(vision_path_root);

    for spec in &manifest.specifications {
        let spec_dir = root.join("forge/registry/specifications").join(&spec.id);
        let spec_path = spec_dir.join("specification.md");

        for bp_entry in &spec.blueprints {
            let bp_dir = spec_dir.join("blueprints").join(&bp_entry.id);
            let bp_path = bp_dir.join("blueprint.md");
            let tasks_dir = bp_dir.join("tasks");

            if !tasks_dir.is_dir() {
                continue;
            }

            for task_entry in &bp_entry.tasks {
                let task_id = &task_entry.id;
                let path = tasks_dir.join(format!("{}.md", task_id));

                if path.is_file()
                    && let Ok(task) = registry::read_task(&path)
                {
                    let global_id = format!("{}-{}-{}", spec.id, bp_entry.id, task_id);

                    all_tasks.insert(
                        global_id.clone(),
                        TaskContext {
                            task,
                            path,
                            blueprint_path: bp_path.clone(),
                            specification_path: spec_path.clone(),
                            vision_path: vision_path.clone(),
                            specification_id: spec.id.clone(),
                        },
                    );
                }
            }
        }
    }

    loop {
        if *shutdown_rx.borrow() {
            return Ok(());
        }

        // Truth Chain: Manifest is authoritative for all task states (S0012-B001-T09)
        let mut manifest = registry::read_manifest(&manifest_path)?;
        let mut current_resolver_map = manifest.to_resolver_map();

        // 0. Deadlock Detection (S0003 2.4)
        Promoter::detect_deadlocks(&current_resolver_map)?;

        // 1. Cleanup DEPRECATED tasks (RE-13)
        for (global_id, resolver_task) in &current_resolver_map {
            if resolver_task.status == TaskStatus::Deprecated {
                let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
                let task_runtime_dir = root.join("forge/.runtime/tasks").join(global_id);

                if workspace_path.exists() || task_runtime_dir.exists() {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Cleaning up DEPRECATED task...",
                        timestamp(),
                        global_id
                    );

                    // 1. Archival Sweep
                    let mut archived_path = None;
                    if let Some(ctx) = all_tasks.get(global_id) {
                        match perform_archival_sweep(&root, &ctx.task, global_id) {
                            Ok(Some(path)) => archived_path = Some(path),
                            Ok(None) => {}
                            Err(e) => {
                                let _ = writeln!(
                                    writer,
                                    "[{}] [GOVERNOR] [{}] Warning: Archival sweep failed: {}",
                                    timestamp(),
                                    global_id,
                                    e
                                );
                            }
                        }
                    }

                    // 2. Worktree/Workspace Pruning
                    if workspace_path.exists() {
                        let ws_manager = WorkspaceManager::new(&root);
                        // We use remove_worktree instead of prune_worktree_safe because deprecated
                        // task branches may not be merged into main.
                        if let Err(e) = ws_manager.remove_worktree(&workspace_path) {
                            let _ = writeln!(
                                writer,
                                "[{}] [GOVERNOR] [{}] Warning: Failed to remove worktree: {}",
                                timestamp(),
                                global_id,
                                e
                            );
                        }

                        // Also attempt to delete the branch if it follows the convention
                        let branch_name = format!("task/{}", global_id);
                        let _ = std::process::Command::new("git")
                            .arg("-C")
                            .arg(&root)
                            .args(["branch", "-D", &branch_name])
                            .output();
                    }

                    // 3. Commit Archive
                    if let Some(archive_base) = archived_path {
                        let ws_manager = WorkspaceManager::new(&root);
                        let commit_msg = format!(
                            "chore({}): archive task logs and pulse state (deprecated)",
                            global_id
                        );
                        let _ = ws_manager.commit_file(&archive_base, &commit_msg);
                    }
                }
            }
        }

        // 2. Promote PENDING tasks whose dependencies are satisfied
        if Promoter::promote_tasks(writer, &all_tasks, &current_resolver_map)? > 0 {
            // Refresh manifest/map after promotions
            manifest = registry::read_manifest(&manifest_path)?;
            current_resolver_map = manifest.to_resolver_map();
        }

        // Check for DEAD-LETTER or STUCK tasks that need escalation
        for (global_id, resolver_task) in &current_resolver_map {
            if resolver_task.status == TaskStatus::DeadLetter {
                let ctx = match all_tasks.get(global_id) {
                    Some(ctx) => ctx,
                    None => {
                        let _ = writeln!(
                            writer,
                            "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight.",
                            timestamp(),
                            global_id
                        );
                        continue;
                    }
                };
                let task = match registry::read_task(&ctx.path) {
                    Ok(t) => t,
                    Err(e) => {
                        let _ = writeln!(
                            writer,
                            "[{}] [GOVERNOR] [{}] Warning: Task file disappeared or is unreadable after pre-flight: {}",
                            timestamp(),
                            global_id,
                            e
                        );
                        continue;
                    }
                };
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                    timestamp(),
                    global_id
                );
                escalation::escalate_dead_letter(
                    executor,
                    &root,
                    &task,
                    &ctx.path,
                    &ctx.blueprint_path,
                    &ctx.specification_path,
                    &ctx.vision_path,
                    &ctx.specification_id,
                    writer,
                    &mut reader,
                    shutdown_rx.clone(),
                )
                .await?;
                return Ok(());
            }

            if resolver_task.status == TaskStatus::Stuck {
                let ctx = match all_tasks.get(global_id) {
                    Some(ctx) => ctx,
                    None => {
                        let _ = writeln!(
                            writer,
                            "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight.",
                            timestamp(),
                            global_id
                        );
                        continue;
                    }
                };
                let task = match registry::read_task(&ctx.path) {
                    Ok(t) => t,
                    Err(e) => {
                        let _ = writeln!(
                            writer,
                            "[{}] [GOVERNOR] [{}] Warning: Task file disappeared or is unreadable after pre-flight: {}",
                            timestamp(),
                            global_id,
                            e
                        );
                        continue;
                    }
                };
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Task is STUCK. Spawning Planner for crisis resolution.",
                    timestamp(),
                    global_id
                );
                escalation::escalate_stuck_task(
                    executor,
                    &root,
                    &task,
                    &ctx.path,
                    &ctx.blueprint_path,
                    &ctx.specification_path,
                    &ctx.vision_path,
                    &ctx.specification_id,
                    writer,
                    &mut reader,
                    shutdown_rx.clone(),
                )
                .await?;
                return Ok(());
            }
        }

        let mut dispatcher =
            Dispatcher::new(executor, &root, writer, &mut reader, shutdown_rx.clone());
        if let Some(result) = dispatcher
            .dispatch(&manifest, &all_tasks, &current_resolver_map)
            .await?
        {
            match result {
                WorkerResult::UserDeclined | WorkerResult::Shutdown => return Ok(()),
                WorkerResult::Success => continue,
            }
        }

        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] No READY, REVIEW, or PROPOSED tasks found. Facility IDLE.",
            timestamp()
        );

        break;
    }

    Ok(())
}
