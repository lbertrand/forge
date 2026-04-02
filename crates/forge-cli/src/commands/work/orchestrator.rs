#[cfg(test)]
pub mod tests;

use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    SpawnConfig, TaskPulsePaths, process_proposed_task, process_ready_task, process_review_task,
    spawn_agent,
};
use anyhow::{Result, anyhow};
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry::{self, Task};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use tokio::task::JoinSet;

pub async fn run_with_writer<W: Write>(
    cwd: PathBuf,
    writer: &mut W,
    continuous: bool,
    max_pulses: Option<u32>,
    max_agents_per_pulse: u32,
    interactive: bool,
    max_concurrent_tasks: usize,
) -> Result<()> {
    // Ensure the Furnace is running before we start the work cycle
    forge_core::launcher::ensure_furnace_running_in_dir(&cwd).await?;

    let mut pulse_count = 0;

    loop {
        if let Some(limit) = max_pulses
            && pulse_count >= limit
        {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Pulse limit reached ({}).",
                timestamp(),
                limit
            )?;
            break;
        }

        let manifest_json = cwd.join("forge/registry/manifest.json");
        let manifest_toon = cwd.join("forge/registry/manifest.toon");

        let manifest_path = if manifest_toon.exists() {
            manifest_toon
        } else if manifest_json.exists() {
            manifest_json
        } else {
            return Err(anyhow!(
                "Manifest not found in forge/registry/. Run 'forge init' first."
            ));
        };

        let manifest = registry::read_manifest(&manifest_path)?;

        let mut all_tasks = HashMap::new();
        for spec in &manifest.specifications {
            if let Some(blueprint_id) = &spec.blueprint {
                let blueprint_dir = cwd.join("forge/registry/blueprints").join(blueprint_id);
                let blueprint_json = blueprint_dir.join("manifest.json");
                let blueprint_toon = blueprint_dir.join("manifest.toon");

                let blueprint_path = if blueprint_toon.exists() {
                    blueprint_toon
                } else {
                    blueprint_json
                };

                let tasks_dir = blueprint_dir.join("tasks");

                if !tasks_dir.is_dir() {
                    continue;
                }

                for entry in std::fs::read_dir(tasks_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_file()
                        && (path.extension().and_then(|s| s.to_str()) == Some("json")
                            || path.extension().and_then(|s| s.to_str()) == Some("toon"))
                    {
                        let ext = path.extension().and_then(|s| s.to_str());
                        let is_toon = ext == Some("toon");
                        let task_id_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");

                        if (is_toon || !all_tasks.contains_key(task_id_stem))
                            && let Ok(task) = registry::read_task(&path)
                        {
                            all_tasks.insert(task.id.clone(), (task, path, blueprint_path.clone()));
                        }
                    }
                }
            }
        }

        let task_map: HashMap<String, registry::Task> = all_tasks
            .values()
            .map(|(t, _, _)| (t.id.clone(), t.clone()))
            .collect();

        let promoted_count = DependencyResolver::identify_promotable_tasks(&task_map)
            .iter()
            .map(|id| {
                let (mut task, path, bp_path) = all_tasks.get(id).unwrap().clone();
                task.status = TaskStatus::Ready;
                let _ = registry::write_task(&path, &task);
                // Update local map so it's picked up in the same pulse
                all_tasks.insert(id.clone(), (task, path, bp_path));
                1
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

        for (task, task_path, blueprint_path) in all_tasks.values() {
            if task.status == TaskStatus::DeadLetter {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                    timestamp(),
                    task.id
                )?;
                escalate_dead_letter(&cwd, task, task_path, blueprint_path, writer).await?;
                return Ok(());
            }
        }

        let proposed_ids: Vec<String> = all_tasks
            .values()
            .filter(|(t, _, _)| t.status == TaskStatus::Proposed)
            .map(|(t, _, _)| t.id.clone())
            .collect();
        
        let review_ids: Vec<String> = all_tasks
            .values()
            .filter(|(t, _, _)| t.status == TaskStatus::Review)
            .map(|(t, _, _)| t.id.clone())
            .collect();
        let ready_ids: Vec<String> = all_tasks
            .values()
            .filter(|(t, _, _)| t.status == TaskStatus::Ready || t.status == TaskStatus::InProgress)
            .map(|(t, _, _)| t.id.clone())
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

        if pulse_count > 0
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
        for task_id in proposed_tasks_sorted {
            if let Some((_, path, blueprint_path)) = all_tasks.get(&task_id) {
                let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task_id);

                let paths = TaskPulsePaths {
                    cwd: &cwd,
                    task_id: &task_id,
                    task_path: path,
                    blueprint_path,
                    workspace_path: &workspace_path,
                };

                let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();

                // Monitor messages while waiting for user input
                let mut process_fut = Box::pin(process_proposed_task(paths, &tx_p, interactive));
                loop {
                    tokio::select! {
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
            if let Some((task, path, blueprint_path)) = all_tasks.get(&task_id) {
                let task = task.clone();
                let path = path.clone();
                let blueprint_path = blueprint_path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                set.spawn(async move {
                    process_review_task(
                        cwd,
                        task,
                        path,
                        blueprint_path,
                        tx,
                        max_agents_per_pulse,
                        interactive,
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
            if let Some((task, path, blueprint_path)) = all_tasks.get(&task_id) {
                let task = task.clone();
                let path = path.clone();
                let blueprint_path = blueprint_path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                set.spawn(async move {
                    process_ready_task(
                        cwd,
                        task,
                        path,
                        blueprint_path,
                        tx,
                        max_agents_per_pulse,
                        interactive,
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
            } else if let Ok(Err(e)) = res {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [SYSTEM] Worker error: {}",
                    timestamp(),
                    e
                )?;
            }
        }

        if !continuous {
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

    writeln!(writer, "\n--- Next Pulse Plan ---")?;
    for id in proposed {
        writeln!(writer, "  [PROPOSED] {}", id)?;
    }
    for id in review {
        writeln!(writer, "  [REVIEW]   {}", id)?;
    }
    for id in ready {
        writeln!(writer, "  [READY]    {}", id)?;
    }
    write!(writer, "\nProceed with pulse? (Y/n): ")?;
    writer.flush()?;

    let mut response = String::new();
    reader.read_line(&mut response)?;
    let response = response.trim().to_lowercase();

    Ok(response.is_empty() || response == "y" || response == "yes")
}

async fn escalate_dead_letter<W: Write>(
    cwd: &Path,
    task: &Task,
    task_path: &Path,
    blueprint_path: &Path,
    writer: &mut W,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    std::fs::create_dir_all(&workspace_path)?;

    let instruction = format!(
        "CRISIS DIALOGUE: Task {} is marked as DEAD-LETTER. Revision of Blueprint {} required.",
        task.id, task.blueprint
    );

    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning PLANNER for DEAD-LETTER resolution...",
        timestamp(),
        task.id
    )?;

    spawn_agent(
        cwd,
        SpawnConfig {
            workspace_path: &workspace_path,
            task_id: &task.id,
            persona_name: "planner",
            extra_instruction: Some(&instruction),
            timeout_minutes: None,
            task_path: Some(task_path),
            blueprint_path: Some(blueprint_path),
        },
    )
    .await?;

    Ok(())
}
