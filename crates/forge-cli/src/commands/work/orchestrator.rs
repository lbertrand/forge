use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{process_ready_task, process_review_task, spawn_agent};
use anyhow::{Result, anyhow};
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, TaskStatus};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use tokio::task::JoinSet;

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    continuous: bool,
    max_pulses: Option<u32>,
    interactive: bool,
) -> Result<()> {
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

        let manifest_path = cwd.join("forge/registry/manifest.json");
        if !manifest_path.exists() {
            return Err(anyhow!(
                "Manifest not found at {}. Run 'forge init' first.",
                manifest_path.display()
            ));
        }

        let tasks_dir = cwd.join("forge/registry/blueprints");
        let mut all_tasks = HashMap::new();
        if tasks_dir.exists() {
            for blueprint_entry in std::fs::read_dir(&tasks_dir)? {
                let blueprint_entry = blueprint_entry?;
                let blueprint_tasks_dir = blueprint_entry.path().join("tasks");
                if blueprint_tasks_dir.exists() {
                    for task_entry in std::fs::read_dir(blueprint_tasks_dir)? {
                        let task_entry = task_entry?;
                        let path = task_entry.path();
                        if path.is_file()
                            && path.extension().and_then(|s| s.to_str()) == Some("json")
                        {
                            let task = registry::read_task(&path)?;
                            all_tasks.insert(task.id.clone(), (task, path));
                        }
                    }
                }
            }
        }

        let just_tasks: HashMap<String, registry::Task> = all_tasks
            .iter()
            .map(|(id, (t, _))| (id.clone(), t.clone()))
            .collect();
        let promotable_ids = DependencyResolver::identify_promotable_tasks(&just_tasks);
        let mut promoted_count = 0;
        for id in promotable_ids {
            if let Some((task, path)) = all_tasks.get_mut(&id) {
                task.status = TaskStatus::Ready;
                registry::write_task(path, task)?;
                promoted_count += 1;
            }
        }

        if promoted_count > 0 {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Promoted {} tasks to READY.",
                timestamp(),
                promoted_count
            )?;
        }

        for (task, _) in all_tasks.values() {
            if task.status == TaskStatus::DeadLetter {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                    timestamp(),
                    task.id
                )?;
                escalate_dead_letter(&cwd, task, writer).await?;
                return Ok(());
            }
        }

        let tasks_vec: Vec<registry::Task> = all_tasks.values().map(|(t, _)| t.clone()).collect();
        let (review_tasks_sorted, ready_tasks_sorted) =
            DependencyResolver::sort_tasks_for_execution(tasks_vec);

        if review_tasks_sorted.is_empty() && ready_tasks_sorted.is_empty() {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] No READY or REVIEW tasks found. Facility IDLE.",
                timestamp()
            )?;
            break;
        }

        if !continuous {
            let review_ids: Vec<String> =
                review_tasks_sorted.iter().map(|t| t.id.clone()).collect();
            let ready_ids: Vec<String> = ready_tasks_sorted.iter().map(|t| t.id.clone()).collect();

            if !handle_interactive_pulse(
                writer,
                interactive,
                &review_ids,
                &ready_ids,
                &mut std::io::stdin().lock(),
                false,
            )? {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [SYSTEM] Pulse cancelled by user.",
                    timestamp()
                )?;
                break;
            }
        }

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

        for task in review_tasks_sorted {
            if let Some((_, path)) = all_tasks.get(&task.id) {
                let task = task.clone();
                let path = path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                set.spawn(async move { process_review_task(cwd, task, path, tx).await });
                if !interactive {
                    break;
                }
            }
        }

        if set.is_empty() || interactive {
            for task in ready_tasks_sorted {
                if let Some((_, path)) = all_tasks.get(&task.id) {
                    let task = task.clone();
                    let path = path.clone();
                    let cwd = cwd.clone();
                    let tx = tx.clone();
                    set.spawn(async move { process_ready_task(cwd, task, path, tx).await });
                    if !interactive {
                        break;
                    }
                }
            }
        }

        drop(tx);

        while let Some(msg) = rx.recv().await {
            writeln!(writer, "{}", msg)?;
            writer.flush()?;
        }

        while let Some(res) = set.join_next().await {
            match res {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => writeln!(
                    writer,
                    "[{}] [GOVERNOR] [ERROR] Task processing failure: {}",
                    timestamp(),
                    e
                )?,
                Err(e) => writeln!(
                    writer,
                    "[{}] [GOVERNOR] [PANIC] Worker panicked: {}",
                    timestamp(),
                    e
                )?,
            }
        }

        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        if !continuous {
            break;
        }
    }

    Ok(())
}

pub(crate) fn handle_interactive_pulse<W: Write, R: BufRead>(
    writer: &mut W,
    interactive: bool,
    review: &[String],
    ready: &[String],
    reader: &mut R,
    force_yes: bool,
) -> Result<bool> {
    if !interactive || force_yes {
        return Ok(true);
    }
    writeln!(writer, "\n--- PROPOSED PULSE ---")?;
    if !review.is_empty() {
        writeln!(writer, "REVIEW: {:?}", review)?;
    }
    if !ready.is_empty() {
        writeln!(writer, "READY:  {:?}", ready)?;
    }
    write!(writer, "\nExecute this pulse? [y/N]: ")?;
    writer.flush()?;
    let mut response = String::new();
    reader.read_line(&mut response)?;
    Ok(response.trim().to_lowercase() == "y")
}

pub async fn escalate_dead_letter<W: Write + Send + 'static>(
    cwd: &Path,
    task: &registry::Task,
    writer: &mut W,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    std::fs::create_dir_all(&workspace_path)?;
    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning Planner for DEAD-LETTER task",
        timestamp(),
        task.id
    )?;
    let instruction = format!(
        "ARCHITECTURAL REVISION REQUIRED: Task {} has been marked as DEAD-LETTER.",
        task.id
    );
    spawn_agent(
        cwd,
        &workspace_path,
        &task.id,
        "planner",
        Some(&instruction),
        None,
        false,
    )
    .await?;
    Ok(())
}
