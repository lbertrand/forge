pub mod archival;
pub mod sorting;

#[cfg(test)]
mod tests;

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

    let manifest_path = cwd.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    }
    let manifest = registry::read_manifest(&manifest_path)?;

    // 1. Collect all tasks with their Global IDs
    let mut all_tasks = HashMap::new();
    let mut approved_tasks = Vec::new();

    for spec in &manifest.specifications {
        let spec_dir = cwd.join("forge/registry/specifications").join(&spec.id);
        for bp_entry in &spec.blueprints {
            let bp_dir = spec_dir.join("blueprints").join(&bp_entry.id);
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
                    let task_id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    let global_id = format!("{}-{}-{}", spec.id, bp_entry.id, task_id);
                    all_tasks.insert(global_id, (task, path));
                }
            }
        }
    }

    // Refresh approved_tasks list from the collected map
    for (global_id, (task, _)) in &all_tasks {
        if task.status == TaskStatus::Verified {
            approved_tasks.push(global_id.clone());
        }
    }

    if approved_tasks.is_empty() {
        println!("No APPROVED tasks ready for merge.");
        return Ok(());
    }

    // 2. Sort approved tasks by dependencies (Note: dependencies should ideally be global_ids now?)
    // For now we assume they are global_ids or we might need mapping.
    let sorted_tasks = sort_approved_tasks(&approved_tasks, &all_tasks)?;

    for global_id in sorted_tasks {
        let (mut task, path) = all_tasks.get(&global_id).unwrap().clone();

        // RE-26: Registry Integrity Check
        let mut ready = true;
        for dep_id in &task.depends_on {
            // Find global ID that matches the dependency (could be local ID or global ID)
            let matching_global_ids: Vec<String> = all_tasks
                .keys()
                .filter(|k| *k == dep_id || k.ends_with(&format!("-{}", dep_id)))
                .cloned()
                .collect();

            if matching_global_ids.is_empty() {
                return Err(anyhow!(
                    "Task {} depends on missing task {}",
                    global_id,
                    dep_id
                ));
            }

            let resolved_dep_id = &matching_global_ids[0];
            let (dep_task, _) = all_tasks.get(resolved_dep_id).unwrap();

            if dep_task.status != TaskStatus::Completed && dep_task.status != TaskStatus::Deprecated
            {
                println!(
                    "Skipping {}: dependency {} is not COMPLETED (status: {})",
                    global_id, dep_id, dep_task.status
                );
                ready = false;
                break;
            }
        }

        if !ready {
            continue;
        }

        let branch_name = format!("task/{}", global_id);

        // Idempotency Check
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
                global_id
            );
        } else {
            println!("Merging Task: {} - {}", global_id, task.title);

            // RE-27: Merge Commit with metadata
            let mut commit_msg = format!(
                "merge({}): {}\n\nRequirements satisfied:\n",
                global_id, task.title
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
                        global_id
                    );
                    return Err(anyhow!(
                        "Merge conflict in {}: {}\n{}",
                        global_id,
                        stdout,
                        stderr
                    ));
                }
                return Err(anyhow!(
                    "Failed to merge task {}: {}\n{}",
                    global_id,
                    stdout,
                    stderr
                ));
            }
        }

        // Update status
        task.status = TaskStatus::Completed;
        registry::write_task(&path, &task, Some(&global_id))?;

        // Update in-memory map
        if let Some(entry) = all_tasks.get_mut(&global_id) {
            entry.0.status = TaskStatus::Completed;
        }

        println!("Task {} integrated successfully.", global_id);

        // Delete the task branch
        let _ = Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["branch", "-D", &branch_name])
            .output();

        let workspace_path = cwd.join("forge/.runtime/workspaces").join(&global_id);

        // 3. Prune workspace
        if workspace_path.exists() {
            let ws_manager = WorkspaceManager::new(&cwd);
            if let Err(e) = ws_manager.prune_worktree_safe(&workspace_path, &main_branch) {
                eprintln!("Warning: Failed to prune worktree for {}: {}", global_id, e);
            }
        }

        // Archival Sweep (Requires global_id for correct archiving)
        match perform_archival_sweep(&cwd, &task, &global_id) {
            Ok(archive_base) => {
                // Commit the archives to the main branch
                if let Some(repo_root) = WorkspaceManager::find_git_root_from(&archive_base) {
                    let ws = WorkspaceManager::new(&repo_root);
                    let commit_msg =
                        format!("chore({}): archive task logs and pulse state", global_id);
                    let _ = ws.commit_file(&archive_base, &commit_msg);
                }
            }
            Err(e) => eprintln!("Warning: Archival sweep failed for {}: {}", global_id, e),
        }
    }

    // RE-23: Truncate the global audit log to prevent unbounded growth
    // Per-task entries have already been archived in perform_archival_sweep
    let logger = forge_core::audit::AuditLog::new(&cwd);
    if logger.log_path.exists() {
        let _ = std::fs::write(&logger.log_path, "");
    }

    Ok(())
}
