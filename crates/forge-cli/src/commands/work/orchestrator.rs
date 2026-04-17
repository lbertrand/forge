mod escalation;
#[cfg(test)]
pub mod tests;

use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    TaskPulsePaths, process_proposed_task, process_ready_task, process_review_task,
};
use anyhow::{Result, anyhow};
use escalation::escalate_dead_letter;
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, Task, TaskStatus};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use tokio::task::JoinSet;

struct TaskContext {
    task: Task,
    path: PathBuf,
    blueprint_path: PathBuf,
    specification_path: PathBuf,
    vision_path: Option<PathBuf>,
    specification_id: String,
}

pub async fn run_with_writer<W: Write>(
    cwd: PathBuf,
    continuous: bool,
    interactive: bool,
    max_concurrent_tasks: usize,
    max_agents_per_pulse: u32,
    writer: &mut W,
) -> Result<()> {
    let mut pulse_count = 0;
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);

    // Spawn a task to listen for CTRL-C and signal shutdown
    let shutdown_tx_clone = shutdown_tx.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = shutdown_tx_clone.send(true);
        }
    });

    loop {
        if *shutdown_rx.borrow() {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Shutdown requested by user. Exiting.",
                timestamp()
            )?;
            break;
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

        let promoted_count = DependencyResolver::identify_promotable_tasks(&task_map)
            .iter()
            .map(|id| {
                let ctx = all_tasks.get_mut(id).unwrap();
                match registry::transition_task(
                    &ctx.path,
                    TaskStatus::Pending,
                    TaskStatus::Ready,
                    Some(registry::AgentRole::Governor),
                    Some(id),
                ) {
                    Ok(_) => {
                        ctx.task.status = TaskStatus::Ready;
                        1
                    }
                    Err(_) => 0,
                }
            })
            .sum::<u32>();

        if promoted_count > 0 {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Promoted {} tasks to READY.",
                timestamp(),
                promoted_count
            )?;
        }

        for (global_id, ctx) in all_tasks.iter() {
            if ctx.task.status == TaskStatus::DeadLetter {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                    timestamp(),
                    global_id
                )?;
                if let Err(e) = escalate_dead_letter(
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
                .await
                {
                    if e.to_string() == "Shutdown requested by user" {
                        return Ok(());
                    }
                    return Err(e);
                }
                return Ok(());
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

        if proposed_tasks_sorted.is_empty()
            && review_tasks_sorted.is_empty()
            && ready_tasks_sorted.is_empty()
        {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] No READY, REVIEW, or PROPOSED tasks found. Facility IDLE.",
                timestamp()
            )?;
            break;
        }

        if pulse_count == 0
            && !continuous
            && !handle_interactive_pulse(
                writer,
                interactive,
                &proposed_tasks_sorted,
                &review_tasks_sorted,
                &ready_tasks_sorted,
                &mut std::io::stdin().lock(),
                false,
            )?
        {
            break;
        }

        // 1. Process PROPOSED tasks (HITL Approval)
        for global_id in proposed_tasks_sorted {
            if let Some(ctx) = all_tasks.get(&global_id) {
                let workspace_path = cwd.join("forge/.runtime/workspaces").join(&global_id);
                let paths = TaskPulsePaths {
                    cwd: &cwd,
                    task_id: &ctx.task.id,
                    global_id: &global_id,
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
                    interactive,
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
                            res?;
                            // Drain any remaining messages
                            drop(process_fut);
                            drop(tx_p);
                            while let Some(msg) = rx_p.recv().await {
                                writeln!(writer, "{}", msg)?;
                            }
                            break;
                        }
                        msg = rx_p.recv() => {
                            if let Some(msg) = msg {
                                writeln!(writer, "{}", msg)?;
                            }
                        }
                    }
                }
            }
        }

        // 2. Process REVIEW and READY tasks
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Pulse #{} Initiated. Processing {} REVIEW and {} READY tasks.",
            timestamp(),
            pulse_count + 1,
            review_tasks_sorted.len(),
            ready_tasks_sorted.len()
        )?;
        pulse_count += 1;

        let mut set = JoinSet::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut tasks_spawned = 0;
        let actual_max_concurrent = if interactive { 1 } else { max_concurrent_tasks };

        for task_id in review_tasks_sorted {
            if tasks_spawned >= actual_max_concurrent {
                break;
            }
            if let Some(ctx) = all_tasks.get(&task_id) {
                let task = ctx.task.clone();
                let path = ctx.path.clone();
                let bp_path = ctx.blueprint_path.clone();
                let sp_path = ctx.specification_path.clone();
                let v_path = ctx.vision_path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                let shutdown_rx_clone = shutdown_rx.clone();
                set.spawn(async move {
                    process_review_task(
                        cwd,
                        task,
                        path,
                        Some(bp_path),
                        Some(sp_path),
                        v_path,
                        tx,
                        max_agents_per_pulse,
                        interactive,
                        shutdown_rx_clone,
                    )
                    .await
                });
                tasks_spawned += 1;
            }
        }

        for task_id in ready_tasks_sorted {
            if tasks_spawned >= actual_max_concurrent {
                break;
            }
            if let Some(ctx) = all_tasks.get(&task_id) {
                let task = ctx.task.clone();
                let path = ctx.path.clone();
                let bp_path = ctx.blueprint_path.clone();
                let sp_path = ctx.specification_path.clone();
                let v_path = ctx.vision_path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                let shutdown_rx_clone = shutdown_rx.clone();
                set.spawn(async move {
                    process_ready_task(
                        cwd,
                        task,
                        path,
                        Some(bp_path),
                        Some(sp_path),
                        v_path,
                        tx,
                        max_agents_per_pulse,
                        interactive,
                        shutdown_rx_clone,
                    )
                    .await
                });
                tasks_spawned += 1;
            }
        }

        drop(tx);

        while let Some(msg) = rx.recv().await {
            writeln!(writer, "{}", msg)?;
        }

        while let Some(res) = set.join_next().await {
            if let Err(e) = res {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [SYSTEM] Worker panicked: {}",
                    timestamp(),
                    e
                )?;
            } else if let Ok(Err(e)) = res
                && e.to_string() != "Shutdown requested by user"
            {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [SYSTEM] Worker error: {}",
                    timestamp(),
                    e
                )?;
                if e.to_string().contains("API limit") || e.to_string().contains("facility stopped") {
                    return Err(e);
                }
            }
        }

        if *shutdown_rx.borrow() {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Shutdown requested by user. Pulse aborted.",
                timestamp()
            )?;
            break;
        }

        if !continuous && !interactive {
            break;
        }
    }

    Ok(())
}

pub(crate) fn handle_interactive_pulse<W: Write, R: BufRead>(
    writer: &mut W,
    interactive: bool,
    proposed: &[String],
    review: &[String],
    ready: &[String],
    reader: &mut R,
    force_yes: bool,
) -> Result<bool> {
    if force_yes || !interactive {
        return Ok(true);
    }

    writeln!(writer, "\nProceed with pulse? (Y/n): ")?;
    for id in proposed {
        writeln!(writer, "  [PROPOSED] {}", id)?;
    }
    for id in review {
        writeln!(writer, "  [REVIEW]   {}", id)?;
    }
    for id in ready {
        writeln!(writer, "  [READY]    {}", id)?;
    }
    write!(writer, "Y/n: ")?;
    writer.flush()?;

    let mut response = String::new();
    reader.read_line(&mut response)?;
    let response = response.trim().to_lowercase();

    Ok(response.is_empty() || response == "y" || response == "yes")
}
