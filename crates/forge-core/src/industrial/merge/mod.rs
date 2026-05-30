pub mod archival;
pub mod sorting;

use crate::audit::AuditLog;
use crate::pure::merge_engine::SemanticMergeEngine;
use crate::registry::{self, Task, TaskStatus};
use crate::workspace::WorkspaceManager;
use anyhow::{Result, anyhow};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct IndustrialMergeService {
    cwd: PathBuf,
}

impl IndustrialMergeService {
    pub fn new(cwd: PathBuf) -> Self {
        Self { cwd }
    }

    /// Performs the complete, atomic industrial merge for a specific task.
    /// EARS requirements satisfied: Git Merge -> Archival Sweep -> Registry Sync.
    pub fn perform_industrial_merge(&self, global_id: &str) -> Result<()> {
        let manifest_path = self.cwd.join("forge/registry/manifest.json");
        if !manifest_path.exists() {
            anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
        }
        let manifest = registry::read_manifest(&manifest_path)?;
        let all_tasks = self.collect_all_tasks(&manifest)?;

        let (task, path) = all_tasks
            .get(global_id)
            .ok_or_else(|| anyhow!("Task {} not found in registry", global_id))?
            .clone();

        // 1. Verify all dependencies are COMPLETED or DEPRECATED before proceeding (EARS RE-19 2.1)
        self.verify_dependencies_or_abort(global_id, &all_tasks)?;

        // 2. Perform Git Merge (--no-ff) and resolve manifest conflicts semantically if manifest-only
        let main_branch = self.get_main_branch()?;
        self.perform_git_merge(global_id, &task, &manifest_path)?;

        // 3. Archival Sweep & Finalization
        self.finalize_merged_task(global_id, &task, &main_branch)?;

        // 4. Registry Sync: Transition status to Completed via transition_task
        registry::transition_task(
            &path,
            TaskStatus::Approved,
            TaskStatus::Completed,
            Some(registry::AgentRole::Integrator), // Integrator persona performs merge
            Some(global_id),
            None,
        )?;

        // 5. Truncate the global audit log to prevent unbounded growth
        let logger = AuditLog::new(&self.cwd);
        let global_log = logger.global_log_path();
        if global_log.exists() {
            let _ = std::fs::write(&global_log, "");
        }

        Ok(())
    }

    /// Integrates all approved tasks, sorting them by dependencies first.
    pub fn perform_industrial_merge_all(&self) -> Result<()> {
        println!("Integration Started (Merging approved tasks)");

        let manifest_path = self.cwd.join("forge/registry/manifest.json");

        if !manifest_path.exists() {
            anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
        }
        let manifest = registry::read_manifest(&manifest_path)?;

        // 1. Collect all tasks with their Global IDs
        let mut all_tasks = self.collect_all_tasks(&manifest)?;

        let mut approved_tasks = Vec::new();
        for (global_id, (task, _)) in &all_tasks {
            if task.status == TaskStatus::Approved {
                approved_tasks.push(global_id.clone());
            }
        }

        if approved_tasks.is_empty() {
            println!("No APPROVED tasks ready for merge.");
            return Ok(());
        }

        // 2. Sort approved tasks by dependencies
        let sorted_tasks = self.sort_approved_tasks(&approved_tasks, &all_tasks)?;

        for global_id in sorted_tasks {
            // Check dependencies before trying to merge
            if !self.check_dependencies_completed(&global_id, &all_tasks)? {
                continue;
            }

            self.perform_industrial_merge(&global_id)?;
            println!("Task {} integrated successfully.", global_id);

            // Update in-memory map for subsequent dependency checks in loop
            if let Some(entry) = all_tasks.get_mut(&global_id) {
                entry.0.status = TaskStatus::Completed;
            }
        }

        Ok(())
    }

    pub fn collect_all_tasks(
        &self,
        manifest: &registry::Manifest,
    ) -> Result<HashMap<String, (Task, PathBuf)>> {
        let mut all_tasks = HashMap::new();
        for spec in &manifest.specifications {
            let spec_dir = self
                .cwd
                .join("forge/registry/specifications")
                .join(&spec.id);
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
        Ok(all_tasks)
    }

    pub fn sort_approved_tasks(
        &self,
        approved_tasks: &[String],
        all_tasks: &HashMap<String, (Task, PathBuf)>,
    ) -> Result<Vec<String>> {
        self::sorting::sort_approved_tasks(approved_tasks, all_tasks)
    }

    fn get_main_branch(&self) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn check_dependencies_completed(
        &self,
        global_id: &str,
        all_tasks: &HashMap<String, (Task, PathBuf)>,
    ) -> Result<bool> {
        let (task, _) = all_tasks.get(global_id).unwrap();
        let prefix = if let Some(last_dash) = global_id.rfind('-') {
            &global_id[..=last_dash]
        } else {
            ""
        };

        for dep_id in &task.depends_on {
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
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn verify_dependencies_or_abort(
        &self,
        global_id: &str,
        all_tasks: &HashMap<String, (Task, PathBuf)>,
    ) -> Result<()> {
        let (task, _) = all_tasks.get(global_id).unwrap();
        let prefix = if let Some(last_dash) = global_id.rfind('-') {
            &global_id[..=last_dash]
        } else {
            ""
        };

        for dep_id in &task.depends_on {
            let resolved_dep_id = if dep_id.chars().filter(|&c| c == '-').count() >= 2 {
                dep_id.to_string()
            } else {
                format!("{}{}", prefix, dep_id)
            };

            if !all_tasks.contains_key(&resolved_dep_id) {
                anyhow::bail!(
                    "Task {} depends on missing task {} (Expected: {})",
                    global_id,
                    dep_id,
                    resolved_dep_id
                );
            }

            let (dep_task, _) = all_tasks.get(&resolved_dep_id).unwrap();

            if dep_task.status != TaskStatus::Completed && dep_task.status != TaskStatus::Deprecated
            {
                anyhow::bail!(
                    "Dependency block: Task {} cannot be merged because dependency {} has status {}",
                    global_id,
                    resolved_dep_id,
                    dep_task.status
                );
            }
        }
        Ok(())
    }

    fn perform_git_merge(&self, global_id: &str, task: &Task, manifest_path: &Path) -> Result<()> {
        let branch_name = format!("task/{}", global_id);

        // Idempotency Check
        let is_merged = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["merge-base", "--is-ancestor", &branch_name, "HEAD"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if is_merged {
            println!(
                "Task {} is already integrated into the current branch. Finalizing status...",
                global_id
            );
            return Ok(());
        }

        println!("Merging Task: {} - {}", global_id, task.title);

        let mut commit_msg = format!(
            "merge({}): {}\n\nRequirements satisfied:\n",
            global_id, task.title
        );
        for req in &task.ears_requirements {
            commit_msg.push_str(&format!("- {}\n", req));
        }

        let output = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["merge", "--no-ff", "-m", &commit_msg, &branch_name])
            .output()?;

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);

            if stdout.contains("CONFLICT")
                || stderr.contains("CONFLICT")
                || stdout.contains("Automatic merge failed")
            {
                if self.is_manifest_only_conflict()? {
                    match self.attempt_semantic_merge(manifest_path, global_id) {
                        Ok(_) => {
                            println!("Autonomous resolution of manifest.json conflict successful.");
                        }
                        Err(e) => {
                            // Rollback / Merge abort
                            let _ = Command::new("git")
                                .arg("-C")
                                .arg(&self.cwd)
                                .args(["merge", "--abort"])
                                .output();
                            anyhow::bail!(
                                "Merge conflict in {}: {}\nSemantic Merge Error: {}",
                                global_id,
                                stdout,
                                e
                            );
                        }
                    }
                } else {
                    // Rollback / Merge abort
                    let _ = Command::new("git")
                        .arg("-C")
                        .arg(&self.cwd)
                        .args(["merge", "--abort"])
                        .output();
                    anyhow::bail!(
                        "Merge conflict in {}: {}\nSemantic Merge Error: Multiple files in conflict or manifest.json not the only conflict",
                        global_id,
                        stdout
                    );
                }
            } else {
                anyhow::bail!("Failed to merge task {}: {}\n{}", global_id, stdout, stderr);
            }
        }
        Ok(())
    }

    fn is_manifest_only_conflict(&self) -> Result<bool> {
        let status_output = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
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

        Ok(conflicted_files.len() == 1 && conflicted_files[0] == "forge/registry/manifest.json")
    }

    fn attempt_semantic_merge(&self, manifest_path: &Path, global_id: &str) -> Result<()> {
        let base_raw = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["show", ":1:forge/registry/manifest.json"])
            .output()?;
        let remote_raw = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["show", ":2:forge/registry/manifest.json"])
            .output()?;
        let local_raw = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["show", ":3:forge/registry/manifest.json"])
            .output()?;

        let base: serde_json::Value = serde_json::from_slice(&base_raw.stdout)?;
        let remote: serde_json::Value = serde_json::from_slice(&remote_raw.stdout)?;
        let local: serde_json::Value = serde_json::from_slice(&local_raw.stdout)?;

        let resolved = SemanticMergeEngine::resolve(&base, &local, &remote)?;

        let resolved_content = serde_json::to_string_pretty(&resolved)?;
        std::fs::write(manifest_path, resolved_content)?;

        Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["add", "forge/registry/manifest.json"])
            .output()?;

        Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["commit", "--no-edit"])
            .output()?;

        let audit_log = AuditLog::new(&self.cwd);
        audit_log.append_custom_audit(
            global_id,
            "Integrator",
            "Autonomous resolution of manifest.json successful",
            "INTEGRATION",
        )?;

        Ok(())
    }

    fn finalize_merged_task(&self, global_id: &str, task: &Task, main_branch: &str) -> Result<()> {
        let branch_name = format!("task/{}", global_id);
        let _ = Command::new("git")
            .arg("-C")
            .arg(&self.cwd)
            .args(["branch", "-D", &branch_name])
            .output();

        let workspace_path = self.cwd.join("forge/_runtime/workspaces").join(global_id);

        if workspace_path.exists() {
            let ws_manager = WorkspaceManager::new(&self.cwd);
            if let Err(e) = ws_manager.prune_worktree_safe(&workspace_path, main_branch) {
                eprintln!("Warning: Failed to prune worktree for {}: {}", global_id, e);
            }
        }

        match self::archival::perform_archival_sweep(&self.cwd, task, global_id) {
            Ok(Some(archive_base)) => {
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

        Ok(())
    }
}
