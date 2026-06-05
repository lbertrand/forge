use crate::audit::AuditLog;
use crate::pure::merge_engine::SemanticMergeEngine;
use crate::registry::Task;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Handles git-related operations and semantic manifest merging.
pub struct MergeGitService {
    root_dir: PathBuf,
}

impl MergeGitService {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    pub fn get_main_branch(&self) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn perform_git_merge(
        &self,
        global_id: &str,
        task: &Task,
        manifest_path: &Path,
    ) -> Result<()> {
        let branch_name = format!("task/{}", global_id);

        if self.is_already_merged(&branch_name)? {
            eprintln!(
                "Task {} is already integrated into the current branch. Finalizing status...",
                global_id
            );
            return Ok(());
        }

        eprintln!("Merging Task: {} - {}", global_id, task.title);

        let commit_msg = self.build_merge_commit_message(global_id, task);

        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["merge", "--no-ff", "-m", &commit_msg, &branch_name])
            .output()?;

        if !output.status.success() {
            self.handle_merge_failure(global_id, manifest_path, &output)?;
        }
        Ok(())
    }

    fn is_already_merged(&self, branch_name: &str) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["merge-base", "--is-ancestor", branch_name, "HEAD"])
            .output();

        match output {
            Ok(o) => Ok(o.status.success()),
            Err(_) => Ok(false),
        }
    }

    fn build_merge_commit_message(&self, global_id: &str, task: &Task) -> String {
        let mut msg = format!(
            "merge({}): {}\n\nRequirements satisfied:\n",
            global_id, task.title
        );
        for req in &task.ears_requirements {
            msg.push_str(&format!("- {}\n", req));
        }
        msg
    }

    fn handle_merge_failure(
        &self,
        global_id: &str,
        manifest_path: &Path,
        output: &std::process::Output,
    ) -> Result<()> {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if stdout.contains("CONFLICT")
            || stderr.contains("CONFLICT")
            || stdout.contains("Automatic merge failed")
        {
            if self.is_manifest_only_conflict()? {
                return self.attempt_semantic_merge(manifest_path, global_id);
            } else {
                self.abort_merge()?;
                anyhow::bail!(
                    "Merge conflict in {}: {}\nSemantic Merge Error: Multiple files in conflict or manifest.json not the only conflict",
                    global_id,
                    stdout
                );
            }
        }
        anyhow::bail!("Failed to merge task {}: {}\n{}", global_id, stdout, stderr);
    }

    fn abort_merge(&self) -> Result<()> {
        Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["merge", "--abort"])
            .output()?;
        Ok(())
    }

    pub fn is_manifest_only_conflict(&self) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["status", "--porcelain"])
            .output()?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut conflicted_files = Vec::new();
        for line in stdout.lines() {
            if self.is_conflict_line(line) {
                let path = line[3..].trim();
                conflicted_files.push(path);
            }
        }

        Ok(conflicted_files.len() == 1 && conflicted_files[0] == "forge/registry/manifest.json")
    }

    fn is_conflict_line(&self, line: &str) -> bool {
        line.starts_with("UU")
            || line.starts_with("AA")
            || line.starts_with("UD")
            || line.starts_with("DU")
    }

    pub fn attempt_semantic_merge(&self, manifest_path: &Path, global_id: &str) -> Result<()> {
        let base = self.git_show(":1:forge/registry/manifest.json")?;
        let remote = self.git_show(":2:forge/registry/manifest.json")?;
        let local = self.git_show(":3:forge/registry/manifest.json")?;

        let resolved = SemanticMergeEngine::resolve(&base, &local, &remote)?;

        let resolved_content = serde_json::to_string_pretty(&resolved)?;
        std::fs::write(manifest_path, resolved_content)?;

        self.git_add("forge/registry/manifest.json")?;
        self.git_commit_no_edit()?;

        let audit_log = AuditLog::new(&self.root_dir);
        audit_log.append_custom_audit(
            global_id,
            "Integrator",
            "Autonomous resolution of manifest.json successful",
            "INTEGRATION",
        )?;

        Ok(())
    }

    fn git_show(&self, path: &str) -> Result<serde_json::Value> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["show", path])
            .output()?;
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    fn git_add(&self, path: &str) -> Result<()> {
        Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["add", path])
            .output()?;
        Ok(())
    }

    fn git_commit_no_edit(&self) -> Result<()> {
        Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["commit", "--no-edit"])
            .output()?;
        Ok(())
    }
}
