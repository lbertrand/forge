mod escalation;
#[cfg(test)]
pub mod tests;

use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    TaskPulsePaths, WorkerResult, process_proposed_task, process_ready_task, process_review_task,
};
use anyhow::{Result, anyhow};
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, TaskStatus};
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

#[allow(clippy::too_many_arguments)]
pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    max_agents_per_pulse: u32,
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
    let manifest_path = cwd.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    }

    let manifest = registry::read_manifest(&manifest_path)?;

    let mut all_tasks: HashMap<String, TaskContext> = HashMap::new();
    let vision_path_root = cwd.join("forge/registry/vision.md");
    let vision_path = if vision_path_root.exists() {
        Some(vision_path_root)
    } else {
        None
    };

    for spec in &manifest.specifications {
        let spec_dir = cwd.join("forge/registry/specifications").join(&spec.id);
        let spec_path = spec_dir.join("specification.md");

        for bp_entry in &spec.blueprints {
            let bp_dir = spec_dir.join("blueprints").join(&bp_entry.id);
            let bp_path = bp_dir.join("blueprint.md");
            let tasks_dir = bp_dir.join("tasks");

            if !tasks_dir.is_dir() {
                continue;
            }

            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file()
                    && path.extension().and_then(|s| s.to_str()) == Some("json")
                    && let Ok(task) = registry::read_task(&path)
                {
                    let task_id_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    let global_id = format!("{}-{}-{}", spec.id, bp_entry.id, task_id_stem);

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

    let task_map: HashMap<String, registry::Task> = all_tasks
        .iter()
        .map(|(global_id, ctx)| (global_id.clone(), ctx.task.clone()))
        .collect();

    let _promoted_count = DependencyResolver::identify_promotable_tasks(&task_map)
        .iter()
        .map(|id| {
            let ctx = all_tasks.get_mut(id).unwrap();
            if let Err(e) = registry::transition_task(
                &ctx.path,
                TaskStatus::Pending,
                TaskStatus::Ready,
                Some(registry::AgentRole::Governor),
                Some(id),
            ) {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Failed to promote task: {}",
                    timestamp(),
                    id,
                    e
                )
                .unwrap();
            } else {
                ctx.task.status = TaskStatus::Ready;
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [SYSTEM] Promoted 1 tasks to READY.",
                    timestamp()
                )
                .unwrap();
            }
        })
        .count();

    // Check for DEAD-LETTER tasks that need escalation
    for (global_id, ctx) in &all_tasks {
        if ctx.task.status == TaskStatus::DeadLetter {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                timestamp(),
                global_id
            )?;
            return escalation::escalate_dead_letter(
                &cwd,
                &ctx.task,
                &ctx.path,
                &ctx.blueprint_path,
                &ctx.specification_path,
                &ctx.vision_path,
                &ctx.specification_id,
                writer,
                shutdown_rx.clone(),
            )
            .await;
        }
    }

    let proposed_ids: Vec<String> = all_tasks
        .iter()
        .filter(|(_, ctx)| ctx.task.status == TaskStatus::Proposed)
        .map(|(global_id, _)| global_id.clone())
        .collect();

    let review_ids: Vec<String> = all_tasks
        .iter()
        .filter(|(_, ctx)| ctx.task.status == TaskStatus::Review)
        .map(|(global_id, _)| global_id.clone())
        .collect();
    let ready_ids: Vec<String> = all_tasks
        .iter()
        .filter(|(_, ctx)| {
            ctx.task.status == TaskStatus::Ready || ctx.task.status == TaskStatus::InProgress
        })
        .map(|(global_id, _)| global_id.clone())
        .collect();

    let proposed_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
        &proposed_ids,
        &task_map,
        &manifest.production_schedule,
    );
    let review_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
        &review_ids,
        &task_map,
        &manifest.production_schedule,
    );
    let ready_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
        &ready_ids,
        &task_map,
        &manifest.production_schedule,
    );

    // 1. Prioritize PROPOSED tasks (HITL Approval)
    if let Some(global_id) = proposed_tasks_sorted.first() {
        if let Some(ctx) = all_tasks.get(global_id) {
            let workspace_path = cwd.join("forge/.runtime/workspaces").join(global_id);
            let paths = TaskPulsePaths {
                cwd: &cwd,
                task_id: &ctx.task.id,
                global_id,
                task_path: &ctx.path,
                blueprint_path: Some(&ctx.blueprint_path),
                specification_path: Some(&ctx.specification_path),
                vision_path: ctx.vision_path.as_deref(),
                workspace_path: &workspace_path,
            };

            let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();

            // Monitor messages while waiting for user input
            let mut process_fut = Box::pin(process_proposed_task(
                paths,
                &tx_p,
                true, // Always interactive
                shutdown_rx.clone(),
            ));
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            return Ok(()); // Shutdown requested
                        }
                    }
                    res = &mut process_fut => {
                        match res {
                            Ok(_) => {
                                // Drain any remaining messages
                                drop(process_fut);
                                drop(tx_p);
                                while let Some(msg) = rx_p.recv().await {
                                    writeln!(writer, "{}", msg)?;
                                }
                                break;
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    msg = rx_p.recv() => {
                        if let Some(msg) = msg {
                            writeln!(writer, "{}", msg)?;
                        }
                    }
                }
            }
            return Ok(());
        }
    }

    // 2. Process highest priority REVIEW task
    if let Some(global_id) = review_tasks_sorted.first() {
        if let Some(ctx) = all_tasks.get(global_id) {
            let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
            let mut process_fut = Box::pin(process_review_task(
                cwd.clone(),
                ctx.task.clone(),
                ctx.path.clone(),
                Some(ctx.blueprint_path.clone()),
                Some(ctx.specification_path.clone()),
                ctx.vision_path.clone(),
                tx_p,
                max_agents_per_pulse,
                true, // Always interactive
                shutdown_rx.clone(),
            ));

            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            return Ok(()); // Shutdown requested
                        }
                    }
                    res = &mut process_fut => {
                        match res {
                            Ok(_) => break,
                            Err(e) => return Err(e),
                        }
                    }
                    msg = rx_p.recv() => {
                        if let Some(msg) = msg {
                            writeln!(writer, "{}", msg)?;
                        }
                    }
                }
            }
            return Ok(());
        }
    }

    // 3. Process highest priority READY/IN_PROGRESS task
    if let Some(global_id) = ready_tasks_sorted.first() {
        if let Some(ctx) = all_tasks.get(global_id) {
            let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
            let mut process_fut = Box::pin(process_ready_task(
                cwd.clone(),
                ctx.task.clone(),
                ctx.path.clone(),
                Some(ctx.blueprint_path.clone()),
                Some(ctx.specification_path.clone()),
                ctx.vision_path.clone(),
                tx_p,
                max_agents_per_pulse,
                true, // Always interactive
                shutdown_rx.clone(),
            ));

            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            return Ok(()); // Shutdown requested
                        }
                    }
                    res = &mut process_fut => {
                        match res {
                            Ok(_) => break,
                            Err(e) => return Err(e),
                        }
                    }
                    msg = rx_p.recv() => {
                        if let Some(msg) = msg {
                            writeln!(writer, "{}", msg)?;
                        }
                    }
                }
            }
            return Ok(());
        }
    }

    writeln!(
        writer,
        "[{}] [GOVERNOR] [SYSTEM] No READY, REVIEW, or PROPOSED tasks found. Facility IDLE.",
        timestamp()
    )?;

    Ok(())
}
