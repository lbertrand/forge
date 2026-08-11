use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct GitManager {
    repo_path: PathBuf,
}

impl GitManager {
    pub fn new(repo_path: PathBuf) -> Self {
        Self { repo_path }
    }

    pub fn add_worktree(&self, branch: &str, path: &Path) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["worktree", "add", "-b", branch, path.to_str().unwrap()])
            .output()?;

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

        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["worktree", "remove", "--force", path.to_str().unwrap()])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to remove worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        // Also delete the branch if we found it
        if let Some(branch_name) = branch {
            let _ = Command::new("git")
                .arg("-C")
                .arg(&self.repo_path)
                .args(["branch", "-D", &branch_name])
                .output();
        }

        Ok(())
    }

    pub fn get_worktree_branch(&self, path: &Path) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()?;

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
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["merge-base", "--is-ancestor", branch, target])
            .output()?;
        Ok(output.status.success())
    }

    pub fn is_inside_work_tree(&self) -> bool {
        Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn commit_file(&self, file_path: &Path, message: &str) -> Result<()> {
        let git_check = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output();

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Err(anyhow!("Not a git repository"));
        }

        let add_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("add")
            .arg(file_path)
            .output()?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage file: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let staged_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["diff", "--cached", "--exit-code"])
            .output()?;

        if staged_output.status.success() {
            return Ok(());
        }

        let commit_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("commit")
            .arg("-m")
            .arg(message)
            .output()?;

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
        let git_check = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output();

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Err(anyhow!("Not a git repository"));
        }

        // Add all changed files in the forge/registry directory
        let add_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("add")
            .arg("forge/registry")
            .output()?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage registry changes: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let staged_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["diff", "--cached", "--exit-code"])
            .output()?;

        if staged_output.status.success() {
            return Ok(());
        }

        let commit_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("commit")
            .arg("-m")
            .arg(message)
            .output()?;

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
        let git_check = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output();

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Err(anyhow!("Not a git repository"));
        }

        let add_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("add")
            .args(["forge", ".agents", ".gitignore"])
            .output()?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage facility changes: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let staged_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["diff", "--cached", "--exit-code"])
            .output()?;

        if staged_output.status.success() {
            return Ok(false);
        }

        let commit_output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("commit")
            .arg("-m")
            .arg(message)
            .output()?;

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
