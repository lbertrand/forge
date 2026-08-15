use crate::workspace::sanitization::{GitRunner, RealGitRunner};
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub struct GitManager {
    repo_path: PathBuf,
    runner: Box<dyn GitRunner>,
}

impl GitManager {
    pub fn new(repo_path: PathBuf) -> Self {
        Self {
            repo_path,
            runner: Box::new(RealGitRunner),
        }
    }

    pub fn with_runner(repo_path: PathBuf, runner: impl GitRunner + 'static) -> Self {
        Self {
            repo_path,
            runner: Box::new(runner),
        }
    }

    pub fn add_worktree(&self, branch: &str, path: &Path) -> Result<()> {
        let output = self.runner.run_git_cmd(
            &self.repo_path,
            &["worktree", "add", "-b", branch, path.to_str().unwrap()],
        )?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to add worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    }

    pub fn remove_worktree(&self, path: &Path) -> Result<()> {
        let branch = self.get_worktree_branch(path).ok();

        let output = self.runner.run_git_cmd(
            &self.repo_path,
            &["worktree", "remove", "--force", path.to_str().unwrap()],
        )?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to remove worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        // Also delete the branch if we found it
        if let Some(branch_name) = branch {
            let _ = self
                .runner
                .run_git_cmd(&self.repo_path, &["branch", "-D", &branch_name]);
        }

        Ok(())
    }

    pub fn get_worktree_branch(&self, path: &Path) -> Result<String> {
        let output = self
            .runner
            .run_git_cmd(path, &["rev-parse", "--abbrev-ref", "HEAD"])?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to get branch: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn is_branch_merged(&self, branch: &str, target: &str) -> Result<bool> {
        if !self.is_inside_work_tree() {
            return Err(anyhow!("Not a git repository"));
        }
        let output = self.runner.run_git_cmd(
            &self.repo_path,
            &["merge-base", "--is-ancestor", branch, target],
        )?;
        Ok(output.status.success())
    }

    pub fn is_inside_work_tree(&self) -> bool {
        self.runner
            .run_git_cmd(&self.repo_path, &["rev-parse", "--is-inside-work-tree"])
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn commit_file(&self, file_path: &Path, message: &str) -> Result<()> {
        let git_check = self
            .runner
            .run_git_cmd(&self.repo_path, &["rev-parse", "--is-inside-work-tree"]);

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Err(anyhow!("Not a git repository"));
        }

        let add_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["add", file_path.to_str().unwrap_or("")])?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage file: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let staged_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["diff", "--cached", "--exit-code"])?;

        if staged_output.status.success() {
            return Ok(());
        }

        let commit_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["commit", "-m", message])?;

        if !commit_output.status.success() {
            let stderr = String::from_utf8_lossy(&commit_output.stderr);
            if stderr.contains("nothing to commit") {
                return Ok(());
            }
            return Err(anyhow!("Failed to commit: {}", stderr));
        }
        Ok(())
    }

    pub fn commit_all(&self, message: &str) -> Result<()> {
        let git_check = self
            .runner
            .run_git_cmd(&self.repo_path, &["rev-parse", "--is-inside-work-tree"]);

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Err(anyhow!("Not a git repository"));
        }

        // Add all changed files in the forge/registry directory
        let add_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["add", "forge/registry"])?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage registry changes: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let staged_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["diff", "--cached", "--exit-code"])?;

        if staged_output.status.success() {
            return Ok(());
        }

        let commit_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["commit", "-m", message])?;

        if !commit_output.status.success() {
            let stderr = String::from_utf8_lossy(&commit_output.stderr);
            if stderr.contains("nothing to commit") {
                return Ok(());
            }
            return Err(anyhow!("Failed to commit all: {}", stderr));
        }
        Ok(())
    }

    pub fn commit_facility_update(&self, message: &str) -> Result<bool> {
        let git_check = self
            .runner
            .run_git_cmd(&self.repo_path, &["rev-parse", "--is-inside-work-tree"]);

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Err(anyhow!("Not a git repository"));
        }

        let add_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["add", "forge", ".agents", ".gitignore"])?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage facility changes: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let staged_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["diff", "--cached", "--exit-code"])?;

        if staged_output.status.success() {
            return Ok(false);
        }

        let commit_output = self
            .runner
            .run_git_cmd(&self.repo_path, &["commit", "-m", message])?;

        if !commit_output.status.success() {
            let stderr = String::from_utf8_lossy(&commit_output.stderr);
            if stderr.contains("nothing to commit") {
                return Ok(false);
            }
            return Err(anyhow!("Failed to commit facility changes: {}", stderr));
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::sanitization::MockGitRunner;

    #[test]
    fn test_git_manager_with_in_memory_mock_runner() {
        let repo_path = PathBuf::from("/virtual/repo");
        let mock_runner = MockGitRunner::new();
        let manager = GitManager::with_runner(repo_path.clone(), mock_runner);

        assert!(manager.is_inside_work_tree());

        let wt_path = PathBuf::from("/virtual/repo/worktree-1");
        manager.add_worktree("feature/test", &wt_path).unwrap();

        manager
            .commit_file(Path::new("test.txt"), "Add test file")
            .unwrap();
        manager.remove_worktree(&wt_path).unwrap();
    }
}
