mod escalation;
#[cfg(test)]
pub mod tests;

use crate::commands::merge::archival::perform_archival_sweep;
use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    RealExecutor, TaskPulsePaths, process_proposed_task_inner, process_ready_task_inner,
    process_review_task_inner,
};
use anyhow::{Result, anyhow};
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace_manager::WorkspaceManager;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

struct TaskContext {
    task: registry::Task,
    path: PathBuf,
    blueprint_path: PathBuf,
    specification_path: PathBuf,
    vision_path: Option<PathBuf>,
    specification_id: String,
}

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    run_with_writer_inner(cwd, writer, std::io::stdin(), shutdown_rx).await
}

#[allow(clippy::too_many_arguments)]
pub async fn run_with_writer_inner<W: Write + Send + 'static, R: std::io::Read>(
    cwd: PathBuf,
    writer: &mut W,
    mut reader: R,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    if *shutdown_rx.borrow() {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Shutdown requested by user. Exiting.",
            timestamp()
        )?;
        return Ok(());
    }
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");
    let executor = RealExecutor;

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
        writeln!(
            writer,
            "[{}] [GOVERNOR] [ERROR] Registry inconsistencies detected. Aborting.",
            timestamp()
        )?;
        for inc in &sync_report.inconsistencies {
            writeln!(writer, "  ⚠ {}", inc)?;
        }
        return Err(anyhow!("Registry inconsistency audit failed."));
    }

    if !sync_report.ears_warnings.is_empty() {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [WARNING] EARS syntax warnings detected.",
            timestamp()
        )?;
        for warning in &sync_report.ears_warnings {
            writeln!(writer, "  ⚠ {}", warning)?;
        }
    }

    let mut all_tasks: HashMap<String, TaskContext> = HashMap::new();

    let vision_path_root = root.join("forge/registry/vision.md");
    let vision_path = if vision_path_root.exists() {
        Some(vision_path_root)
    } else {
        None
    };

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

        // 0. Cleanup DEPRECATED tasks (RE-13)
        for (global_id, resolver_task) in &current_resolver_map {
            if resolver_task.status == TaskStatus::Deprecated {
                let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
                let task_runtime_dir = root.join("forge/.runtime/tasks").join(global_id);

                if workspace_path.exists() || task_runtime_dir.exists() {
                    writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Cleaning up DEPRECATED task...",
                        timestamp(),
                        global_id
                    )?;

                    // 1. Archival Sweep
                    if let Some(ctx) = all_tasks.get(global_id) {
                        if let Err(e) = perform_archival_sweep(&root, &ctx.task, global_id) {
                            writeln!(
                                writer,
                                "[{}] [GOVERNOR] [{}] Warning: Archival sweep failed: {}",
                                timestamp(),
                                global_id,
                                e
                            )?;
                        }
                    }

                    // 2. Worktree/Workspace Pruning
                    if workspace_path.exists() {
                        let ws_manager = WorkspaceManager::new(&root);
                        // We use remove_worktree instead of prune_worktree_safe because deprecated
                        // task branches may not be merged into main.
                        if let Err(e) = ws_manager.remove_worktree(&workspace_path) {
                            writeln!(
                                writer,
                                "[{}] [GOVERNOR] [{}] Warning: Failed to remove worktree: {}",
                                timestamp(),
                                global_id,
                                e
                            )?;
                        }

                        // Also attempt to delete the branch if it follows the convention
                        let branch_name = format!("task/{}", global_id);
                        let _ = std::process::Command::new("git")
                            .arg("-C")
                            .arg(&root)
                            .args(["branch", "-D", &branch_name])
                            .output();
                    }
                }
            }
        }

        let promoted_count = DependencyResolver::identify_promotable_tasks(&current_resolver_map)
            .iter()
            .map(|id| {
                let ctx = all_tasks
                    .get(id)
                    .expect("Task ID not found in all_tasks map");
                if let Err(e) = registry::transition_task(
                    &ctx.path,
                    TaskStatus::Pending,
                    TaskStatus::Ready,
                    Some(registry::AgentRole::Governor),
                    Some(id),
                    None,
                ) {
                    writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Failed to promote task: {}",
                        timestamp(),
                        id,
                        e
                    )
                    .unwrap();
                }
            })
            .count();

        if promoted_count > 0 {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Promoted {} tasks to READY.",
                timestamp(),
                promoted_count
            )?;
            // Refresh manifest/map after promotions
            manifest = registry::read_manifest(&manifest_path)?;
            current_resolver_map = manifest.to_resolver_map();
        }

        // Check for DEAD-LETTER or STUCK tasks that need escalation
        for (global_id, resolver_task) in &current_resolver_map {
            if resolver_task.status == TaskStatus::DeadLetter {
                let ctx = all_tasks.get(global_id).unwrap();
                let task = registry::read_task(&ctx.path)?;
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                    timestamp(),
                    global_id
                )?;
                return escalation::escalate_dead_letter(
                    &executor,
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
                .await;
            }

            if resolver_task.status == TaskStatus::Stuck {
                let ctx = all_tasks.get(global_id).unwrap();
                let task = registry::read_task(&ctx.path)?;
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Task is STUCK. Spawning Planner for crisis resolution.",
                    timestamp(),
                    global_id
                )?;
                return escalation::escalate_stuck_task(
                    &executor,
                    &cwd,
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
                .await;
            }
        }

        let proposed_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Proposed)
            .map(|(global_id, _)| global_id.clone())
            .collect();

        let review_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Review)
            .map(|(global_id, _)| global_id.clone())
            .collect();
        let ready_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Ready || t.status == TaskStatus::InProgress)
            .map(|(global_id, _)| global_id.clone())
            .collect();

        let proposed_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &proposed_ids,
            &current_resolver_map,
            &manifest.production_schedule,
        );
        let review_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &review_ids,
            &current_resolver_map,
            &manifest.production_schedule,
        );
        let ready_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &ready_ids,
            &current_resolver_map,
            &manifest.production_schedule,
        );

        // 1. Prioritize PROPOSED tasks (HITL Approval)
        if let Some(global_id) = proposed_tasks_sorted.first()
            && let Some(ctx) = all_tasks.get(global_id)
        {
            let workspace_path = root.join("forge/.runtime/workspaces").join(global_id);
            let paths = TaskPulsePaths {
                cwd: &root,
                task_id: &ctx.task.id,
                global_id,
                task_path: &ctx.path,
                blueprint_path: Some(&ctx.blueprint_path),
                specification_path: Some(&ctx.specification_path),
                vision_path: ctx.vision_path.as_deref(),
                workspace_path: &workspace_path,
            };

            let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
            let res = process_proposed_task_inner(paths, &tx_p, writer, &mut reader);

            // Drain any messages
            drop(tx_p);
            while let Ok(msg) = rx_p.try_recv() {
                writeln!(writer, "{}", msg)?;
            }

            match res {
                Ok(crate::commands::work::worker::WorkerResult::UserDeclined) => return Ok(()),
                Ok(crate::commands::work::worker::WorkerResult::Shutdown) => return Ok(()),
                Ok(_) => continue, // Re-evaluate
                Err(e) => return Err(e),
            }
        }

        // 2. Process highest priority REVIEW task
        if let Some(global_id) = review_tasks_sorted.first()
            && let Some(ctx) = all_tasks.get(global_id)
        {
            let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
            let mut process_fut = Box::pin(process_review_task_inner(
                &executor,
                root.clone(),
                ctx.task.clone(),
                ctx.path.clone(),
                Some(ctx.blueprint_path.clone()),
                Some(ctx.specification_path.clone()),
                ctx.vision_path.clone(),
                tx_p,
                &mut reader,
                shutdown_rx.clone(),
            ));

            let result = loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            return Ok(()); // Shutdown requested
                        }
                    }
                    res = &mut process_fut => {
                        match res {
                            Ok(r) => break r,
                            Err(e) => return Err(e),
                        }
                    }
                    msg = rx_p.recv() => {
                        if let Some(msg) = msg {
                            writeln!(writer, "{}", msg)?;
                        }
                    }
                }
            };

            match result {
                crate::commands::work::worker::WorkerResult::UserDeclined => return Ok(()),
                crate::commands::work::worker::WorkerResult::Shutdown => return Ok(()),
                _ => continue, // Re-evaluate (e.g. might have transitioned to READY)
            }
        }

        // 3. Process highest priority READY/IN_PROGRESS task
        if let Some(global_id) = ready_tasks_sorted.first()
            && let Some(ctx) = all_tasks.get(global_id)
        {
            let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
            let mut process_fut = Box::pin(process_ready_task_inner(
                &executor,
                root.clone(),
                ctx.task.clone(),
                ctx.path.clone(),
                Some(ctx.blueprint_path.clone()),
                Some(ctx.specification_path.clone()),
                ctx.vision_path.clone(),
                tx_p,
                &mut reader,
                shutdown_rx.clone(),
            ));

            let result = loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            return Ok(()); // Shutdown requested
                        }
                    }
                    res = &mut process_fut => {
                        match res {
                            Ok(r) => break r,
                            Err(e) => return Err(e),
                        }
                    }
                    msg = rx_p.recv() => {
                        if let Some(msg) = msg {
                            writeln!(writer, "{}", msg)?;
                        }
                    }
                }
            };

            match result {
                crate::commands::work::worker::WorkerResult::UserDeclined => return Ok(()),
                crate::commands::work::worker::WorkerResult::Shutdown => return Ok(()),
                _ => continue, // Re-evaluate
            }
        }

        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] No READY, REVIEW, or PROPOSED tasks found. Facility IDLE.",
            timestamp()
        )?;

        break;
    }

    Ok(())
}
