use crate::audit::AuditLog;
use crate::registry::Task;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

/// Handles post-merge cleanup and archival.
pub struct MergeFinalizationService {
    root_dir: PathBuf,
}

impl MergeFinalizationService {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    pub fn finalize_merged_task(
        &self,
        global_id: &str,
        task: &Task,
        main_branch: &str,
    ) -> Result<()> {
        self.prune_task_worktree(global_id, main_branch)?;
        self.delete_task_branch(global_id)?;
        self.perform_archival_sweep(global_id, task)?;
        self.truncate_global_audit_log()?;
        Ok(())
    }

    fn delete_task_branch(&self, global_id: &str) -> Result<()> {
        let branch_name = format!("task/{}", global_id);
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root_dir)
            .args(["branch", "-D", &branch_name])
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.contains("not found") {
                eprintln!(
                    "Warning: Failed to delete branch {}: {}",
                    branch_name, stderr
                );
            }
        }
        Ok(())
    }

    fn prune_task_worktree(&self, global_id: &str, main_branch: &str) -> Result<()> {
        let workspace_path = self
            .root_dir
            .join("forge/_runtime/workspaces")
            .join(global_id);

        if workspace_path.exists() {
            let ws_manager = WorkspaceManager::new(&self.root_dir);
            if let Err(e) = ws_manager.prune_worktree_safe(&workspace_path, main_branch) {
                eprintln!("Warning: Failed to prune worktree for {}: {}", global_id, e);
            }
        }
        Ok(())
    }

    fn perform_archival_sweep(&self, global_id: &str, task: &Task) -> Result<()> {
        match super::archival::perform_archival_sweep(&self.root_dir, task, global_id) {
            Ok(Some(archive_base)) => {
                self.commit_archive(&archive_base, global_id)?;
            }
            Ok(None) => {}
            Err(e) => eprintln!("Warning: Archival sweep failed for {}: {}", global_id, e),
        }
        Ok(())
    }

    fn commit_archive(&self, archive_base: &std::path::Path, global_id: &str) -> Result<()> {
        if let Some(repo_root) = WorkspaceManager::find_git_root_from(archive_base) {
            let ws = WorkspaceManager::new(&repo_root);
            let commit_msg = format!("chore({}): archive task logs and pulse state", global_id);
            let _ = ws.commit_file(archive_base, &commit_msg);
        }
        Ok(())
    }

    fn truncate_global_audit_log(&self) -> Result<()> {
        let logger = AuditLog::new(&self.root_dir);
        let global_log = logger.global_log_path();
        if global_log.exists() {
            let _ = std::fs::write(&global_log, "");
        }
        Ok(())
    }
}
