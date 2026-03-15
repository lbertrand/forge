pub mod archival;
pub mod sorting;

use anyhow::{Result, anyhow};
use forge_core::registry::{self, Task, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use self::sorting::sort_approved_tasks;
use self::archival::perform_archival_sweep;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Integration Started (Merging approved tasks)");

    let main_branch = String::from_utf8_lossy(
        &Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()?
            .stdout,
    )
    .trim()
    .to_string();

    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    // 1. Collect all tasks
    let mut all_tasks = HashMap::new();
    let mut approved_tasks = Vec::new();

    for spec in &manifest.specifications {
        if let Some(blueprint_id) = &spec.blueprint {
            let blueprint_dir = cwd.join("forge/registry/blueprints").join(blueprint_id);
            let tasks_dir = blueprint_dir.join("tasks");

            if !tasks_dir.is_dir() {
                continue;
            }

            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                    let task = registry::read_task(&path)?;
                    all_tasks.insert(task.id.clone(), (task.clone(), path));
                    if task.status == TaskStatus::Approved {
                        approved_tasks.push(task.id.clone());
                    }
                }
            }
        }
    }

    if approved_tasks.is_empty() {
        println!("No APPROVED tasks ready for merge.");
        return Ok(());
    }

    // 2. Sort approved tasks by dependencies
    let sorted_tasks = sort_approved_tasks(&approved_tasks, &all_tasks)?;

    for task_id in sorted_tasks {
        let (mut task, path) = all_tasks.get(&task_id).unwrap().clone();

        // RE-26: Registry Integrity Check
        let mut ready = true;
        for dep_id in &task.depends_on {
            if let Some((dep_task, _)) = all_tasks.get(dep_id) {
                if dep_task.status != TaskStatus::Completed
                    && dep_task.status != TaskStatus::Deprecated
                {
                    println!(
                        "Skipping {}: dependency {} is not COMPLETED (status: {})",
                        task_id, dep_id, dep_task.status
                    );
                    ready = false;
                    break;
                }
            } else {
                return Err(anyhow!(
                    "Task {} depends on missing task {}",
                    task_id,
                    dep_id
                ));
            }
        }

        if !ready {
            continue;
        }

        println!("Merging Task: {} - {}", task.id, task.title);

        let branch_name = format!("task/{}", task.id);

        // RE-27: Merge Commit with metadata
        let mut commit_msg = format!(
            "merge({}): {}\n\nRequirements satisfied:\n",
            task.id, task.title
        );
        for req in &task.ears_requirements {
            commit_msg.push_str(&format!("- {}\n", req));
        }

        let output = Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["merge", "--no-ff", "-m", &commit_msg, &branch_name])
            .output()?;

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stdout.contains("CONFLICT") || stderr.contains("CONFLICT") || stdout.contains("Automatic merge failed") {
                println!(
                    "MERGE CONFLICT in {}. Halting for manual resolution.",
                    task_id
                );
                return Err(anyhow!(
                    "Merge conflict in {}: {}\n{}",
                    task_id,
                    stdout,
                    stderr
                ));
            }
            return Err(anyhow!(
                "Failed to merge task {}: {}\n{}",
                task_id,
                stdout,
                stderr
            ));
        }

        // Update status
        task.status = TaskStatus::Completed;
        registry::write_task(&path, &task)?;
        
        // Update in-memory map for integrity checks of subsequent tasks in this run
        if let Some(entry) = all_tasks.get_mut(&task_id) {
            entry.0.status = TaskStatus::Completed;
        }
        
        println!("Task {} integrated successfully.", task.id);

        // Delete the task branch
        let _ = Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["branch", "-D", &branch_name])
            .output();

        let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);

        // B0008-T03: The Archival Sweep (Must happen BEFORE pruning the worktree)
        if let Err(e) = perform_archival_sweep(&cwd, &task) {
            eprintln!("Warning: Archival sweep failed for {}: {}", task.id, e);
        }

        // 3. Prune workspace
        if workspace_path.exists() {
            let ws_manager = WorkspaceManager::new(&cwd);
            if let Err(e) = ws_manager.prune_worktree_safe(&workspace_path, &main_branch) {
                eprintln!(
                    "Warning: Failed to prune worktree for {}: {}",
                    task.id, e
                );
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
