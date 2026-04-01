pub mod archival;
pub mod sorting;

use self::archival::perform_archival_sweep;
use self::sorting::sort_approved_tasks;
use anyhow::{Result, anyhow};
use console::style;
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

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

    let manifest_json = cwd.join("forge/registry/manifest.json");
    let manifest_toon = cwd.join("forge/registry/manifest.toon");

    let manifest_path = if manifest_toon.exists() {
        manifest_toon
    } else if manifest_json.exists() {
        manifest_json
    } else {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    };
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
                        all_tasks.insert(task.id.clone(), (task.clone(), path));
                    }
                }
            }
        }
    }

    // Refresh approved_tasks list from the collected map
    for (task_id, (task, _)) in &all_tasks {
        if task.status == TaskStatus::Approved {
            approved_tasks.push(task_id.clone());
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
            if let Some((dep_task, _)) = all_tasks.get(dep_id)
                && dep_task.status != TaskStatus::Completed
                && dep_task.status != TaskStatus::Deprecated
            {
                println!(
                    "Skipping {}: dependency {} is not COMPLETED (status: {})",
                    task_id, dep_id, dep_task.status
                );
                ready = false;
                break;
            } else if !all_tasks.contains_key(dep_id) {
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

        let branch_name = format!("task/{}", task.id);

        // Idempotency Check: If the branch is already merged into HEAD,
        // just perform the status update and cleanup.
        let is_merged = Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["merge-base", "--is-ancestor", &branch_name, "HEAD"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if is_merged {
            println!(
                "Task {} is already integrated into the current branch. Finalizing status...",
                task.id
            );
        } else {
            println!("Merging Task: {} - {}", task.id, task.title);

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
                if stdout.contains("CONFLICT")
                    || stderr.contains("CONFLICT")
                    || stdout.contains("Automatic merge failed")
                {
                    println!(
                        "\n{} MERGE CONFLICT in {}. Halting for manual resolution.",
                        style("✘").red().bold(),
                        task_id
                    );
                    println!("{}", style("Next steps:").bold());
                    println!("  1. Resolve the conflicts manually.");
                    println!("  2. Run 'git add <files> && git commit' to finish the merge.");
                    println!("  3. Run 'forge merge' again to finalize the task status.\n");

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
                eprintln!("Warning: Failed to prune worktree for {}: {}", task.id, e);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
