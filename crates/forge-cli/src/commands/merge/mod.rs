pub mod archival;
pub mod sorting;

#[cfg(test)]
mod tests;

use self::archival::perform_archival_sweep;
use self::sorting::sort_approved_tasks;
use anyhow::{Result, anyhow};
use console::style;
use forge_core::audit::AuditLog;
use forge_core::pure::merge_engine::SemanticMergeEngine;
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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

    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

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
                let ext = path.extension().and_then(|s| s.to_str());
                if path.is_file() && (ext == Some("json") || ext == Some("md")) {
                    let task = match registry::read_task(&path) {
                        Ok(task) => task,
                        Err(e) => {
                            return Err(anyhow!(
                                "Critical: Failed to read task at {:?}: {}",
                                path,
                                e
                            ));
                        }
                    };
                    let task_id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    let global_id = format!("{}-{}-{}", spec.id, bp_entry.id, task_id);
                    all_tasks.insert(global_id, (task, path));
                }
            }
        }
    }

    // Refresh approved_tasks list from the collected map
    for (global_id, (task, _)) in &all_tasks {
        if task.status == TaskStatus::Approved {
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
        let (task, path) = all_tasks.get(&global_id).unwrap().clone();

        // RE-26: Registry Integrity Check (Enforce Local-Only: RE-9, RE-25)
        let mut ready = true;
        let prefix = if let Some(last_dash) = global_id.rfind('-') {
            &global_id[..=last_dash]
        } else {
            ""
        };

        for dep_id in &task.depends_on {
            // Resolve local vs global task IDs (RE-31)
            let resolved_dep_id = if dep_id.chars().filter(|&c| c == '-').count() >= 2 {
                dep_id.to_string()
            } else {
                format!("{}{}", prefix, dep_id)
            };

            if !all_tasks.contains_key(&resolved_dep_id) {
                return Err(anyhow!(
                    "Task {} depends on missing task {} (Expected: {})",
                    global_id,
                    dep_id,
                    resolved_dep_id
                ));
            }

            let (dep_task, _) = all_tasks.get(&resolved_dep_id).unwrap();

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
                    // Attempt semantic merge for manifest.json
                    match attempt_semantic_merge(&cwd, &manifest_path, &global_id) {
                        Ok(_) => {
                            println!("Autonomous resolution of manifest.json conflict successful.")
                        }
                        Err(e) => {
                            println!(
                                "\n{} MERGE CONFLICT in {}. Halting for manual resolution.",
                                style("✘").red().bold(),
                                global_id
                            );
                            return Err(anyhow!(
                                "Merge conflict in {}: {}\nSemantic Merge Error: {}",
                                global_id,
                                stdout,
                                e
                            ));
                        }
                    }
                } else {
                    return Err(anyhow!(
                        "Failed to merge task {}: {}\n{}",
                        global_id,
                        stdout,
                        stderr
                    ));
                }
            }
        }

        // Update status via transition_task (S0012 2.1)
        registry::transition_task(
            &path,
            TaskStatus::Approved,
            TaskStatus::Completed,
            Some(registry::AgentRole::Governor), // Governor persona performs merge
            Some(&global_id),
            None,
        )?;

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
            Ok(Some(archive_base)) => {
                // Commit the archives to the main branch
                if let Some(repo_root) = WorkspaceManager::find_git_root_from(&archive_base) {
                    let ws = WorkspaceManager::new(&repo_root);
                    let commit_msg =
                        format!("chore({}): archive task logs and pulse state", global_id);
                    let _ = ws.commit_file(&archive_base, &commit_msg);
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("Warning: Archival sweep failed for {}: {}", global_id, e),
        }
    }

    // RE-23: Truncate the global audit log to prevent unbounded growth
    // Per-task entries have already been archived in perform_archival_sweep
    let logger = forge_core::audit::AuditLog::new(&cwd);
    let global_log = logger.global_log_path();
    if global_log.exists() {
        let _ = std::fs::write(&global_log, "");
    }

    Ok(())
}

fn attempt_semantic_merge(cwd: &Path, manifest_path: &Path, global_id: &str) -> Result<()> {
    // 1. Check if manifest.json is the ONLY file in conflict
    let status_output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["status", "--porcelain"])
        .output()?;

    let status_stdout = String::from_utf8_lossy(&status_output.stdout);
    let mut conflicted_files = Vec::new();
    for line in status_stdout.lines() {
        if line.starts_with("UU")
            || line.starts_with("AA")
            || line.starts_with("UD")
            || line.starts_with("DU")
        {
            let path = line[3..].trim();
            conflicted_files.push(path);
        }
    }

    if conflicted_files.len() != 1 || !conflicted_files[0].contains("manifest.json") {
        return Err(anyhow!(
            "Multiple files in conflict or manifest.json not the only conflict"
        ));
    }

    // 2. Extract Base, Local, and Remote versions of manifest.json
    // Git stages: 1=Base, 2=Ours (HEAD), 3=Theirs (Incoming)
    let base_raw = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["show", ":1:forge/registry/manifest.json"])
        .output()?;
    let remote_raw = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["show", ":2:forge/registry/manifest.json"])
        .output()?;
    let local_raw = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["show", ":3:forge/registry/manifest.json"])
        .output()?;

    let base: serde_json::Value = serde_json::from_slice(&base_raw.stdout)?;
    let remote: serde_json::Value = serde_json::from_slice(&remote_raw.stdout)?;
    let local: serde_json::Value = serde_json::from_slice(&local_raw.stdout)?;

    // 3. Resolve using SemanticMergeEngine
    // local (theirs) applied to remote (ours)
    let resolved = SemanticMergeEngine::resolve(&base, &local, &remote)?;

    // 4. Write resolved manifest and stage it
    let resolved_content = serde_json::to_string_pretty(&resolved)?;
    std::fs::write(manifest_path, resolved_content)?;

    Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["add", "forge/registry/manifest.json"])
        .output()?;

    // 5. Commit the merge
    // Git usually provides a default merge message in MERGE_MSG
    Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["commit", "--no-edit"])
        .output()?;

    // 6. Log to Audit Trail (RE-21, T24)
    let audit_log = AuditLog::new(cwd);
    audit_log.append_custom_audit(
        global_id,
        "Governor",
        "Autonomous resolution of manifest.json successful",
        "INTEGRATION",
    )?;

    Ok(())
}
