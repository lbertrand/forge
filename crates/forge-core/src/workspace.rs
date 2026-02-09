use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Result, anyhow};

pub struct WorkspaceManager {
    repo_path: PathBuf,
}

impl WorkspaceManager {
    pub fn new<P: AsRef<Path>>(repo_path: P) -> Self {
        Self {
            repo_path: repo_path.as_ref().to_path_buf(),
        }
    }

    pub fn add_worktree<P: AsRef<Path>>(&self, branch: &str, path: P) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("worktree")
            .arg("add")
            .arg("-b")
            .arg(branch)
            .arg(path.as_ref())
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to add worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(())
    }

    pub fn remove_worktree<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("worktree")
            .arg("remove")
            .arg(path.as_ref())
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to remove worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(())
    }

    pub fn is_sanitary(&self) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("ls-files")
            .arg("--others")
            .arg("--exclude-standard")
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to check workspace sanity: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(output.stdout.is_empty())
    }

    pub fn sanitize(&self) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("clean")
            .arg("-fd")
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to sanitize workspace: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(())
    }

    pub fn verify_review_readiness(&self) -> Result<()> {
        if !self.is_sanitary()? {
            return Err(anyhow!("Workspace is not sanitary: untracked files found."));
        }
        Ok(())
    }

    pub fn find_forge_root() -> PathBuf {
        let mut git_root = None;

        // Try to find the root via git first
        if let Ok(output) = Command::new("git")
            .arg("rev-parse")
            .arg("--git-common-dir")
            .output()
            && output.status.success()
        {
            let git_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let git_path = PathBuf::from(git_dir);
            if let Some(parent) = git_path.parent() {
                let p = if parent.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    parent
                };
                // If git-common-dir returns a relative path like ".git", we need to make it absolute
                git_root = Some(std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()));
            }
        }

        if let Some(root) = git_root {
            return root;
        }

        // Fallback: search upwards for "forge" directory
        let mut curr = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        loop {
            if curr.join("forge").is_dir() && curr.join("forge/registry").is_dir() {
                return curr;
            }
            if let Some(parent) = curr.parent() {
                curr = parent.to_path_buf();
            } else {
                break;
            }
        }

        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::process::Command;

    #[test]
    fn test_add_worktree() {
        let repo_dir = tempdir().unwrap();
        let worktree_dir = tempdir().unwrap();
        // git worktree add requires the directory to NOT exist or be empty and it will create it.
        let worktree_path = worktree_dir.path().join("wt1");
        
        // Initialize a dummy git repo
        Command::new("git")
            .arg("init")
            .arg(repo_dir.path())
            .output()
            .unwrap();
        
        // Need at least one commit to create a worktree
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(&["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(&["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(&["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());
        manager.add_worktree("test-branch", &worktree_path).unwrap();
        
        assert!(worktree_path.exists());
        assert!(worktree_path.join(".git").exists());
    }

    #[test]
    fn test_remove_worktree() {
        let repo_dir = tempdir().unwrap();
        let worktree_path = repo_dir.path().parent().unwrap().join("wt2");
        
        // Initialize a dummy git repo
        Command::new("git")
            .arg("init")
            .arg(repo_dir.path())
            .output()
            .unwrap();
        
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(&["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(&["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(&["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());
        manager.add_worktree("test-branch-2", &worktree_path).unwrap();
        assert!(worktree_path.exists());

        manager.remove_worktree(&worktree_path).unwrap();
        assert!(!worktree_path.exists());
    }

    #[test]
    fn test_add_worktree_fail() {
        let repo_dir = tempdir().unwrap();
        // Not a git repo
        let manager = WorkspaceManager::new(repo_dir.path());
        let res = manager.add_worktree("branch", repo_dir.path().join("wt"));
        assert!(res.is_err());
    }

    #[test]
    fn test_remove_worktree_fail() {
        let repo_dir = tempdir().unwrap();
        // Not a git repo
        let manager = WorkspaceManager::new(repo_dir.path());
        let res = manager.remove_worktree(repo_dir.path().join("nonexistent"));
        assert!(res.is_err());
    }

    #[test]
    fn test_workspace_sanitization() {
        let repo_dir = tempdir().unwrap();
        // Initialize a dummy git repo
        Command::new("git").arg("init").arg(repo_dir.path()).output().unwrap();
        Command::new("git").arg("-C").arg(repo_dir.path()).args(&["config", "user.email", "you@example.com"]).output().unwrap();
        Command::new("git").arg("-C").arg(repo_dir.path()).args(&["config", "user.name", "Your Name"]).output().unwrap();
        Command::new("git").arg("-C").arg(repo_dir.path()).args(&["commit", "--allow-empty", "-m", "initial commit"]).output().unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());
        
        // Initially sanitary
        assert!(manager.is_sanitary().expect("is_sanitary failed"));
        
        // Create an untracked file
        std::fs::write(repo_dir.path().join("untracked.txt"), "hello").unwrap();
        
        // Should not be sanitary
        assert!(!manager.is_sanitary().expect("is_sanitary failed"));
        
        // Sanitize
        manager.sanitize().expect("sanitize failed");
        
        // Should be sanitary again
        assert!(manager.is_sanitary().expect("is_sanitary failed"));
        assert!(!repo_dir.path().join("untracked.txt").exists());
    }

    #[test]
    fn test_verify_review_readiness() {
        let repo_dir = tempdir().unwrap();
        // Initialize a dummy git repo
        Command::new("git").arg("init").arg(repo_dir.path()).output().unwrap();
        Command::new("git").arg("-C").arg(repo_dir.path()).args(&["config", "user.email", "you@example.com"]).output().unwrap();
        Command::new("git").arg("-C").arg(repo_dir.path()).args(&["config", "user.name", "Your Name"]).output().unwrap();
        Command::new("git").arg("-C").arg(repo_dir.path()).args(&["commit", "--allow-empty", "-m", "initial commit"]).output().unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());
        
        // Sanitary, so ready for review
        assert!(manager.verify_review_readiness().is_ok());
        
        // Create an untracked file
        std::fs::write(repo_dir.path().join("untracked.txt"), "hello").unwrap();
        
        // Not sanitary, so should fail readiness check
        let result = manager.verify_review_readiness();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Workspace is not sanitary"));
    }

    #[test]
    fn test_is_sanitary_fail() {
        let repo_dir = tempdir().unwrap();
        let manager = WorkspaceManager::new(repo_dir.path());
        // Not a git repo, so ls-files should fail
        assert!(manager.is_sanitary().is_err());
    }

    #[test]
    fn test_sanitize_fail() {
        let repo_dir = tempdir().unwrap();
        let manager = WorkspaceManager::new(repo_dir.path());
        // Not a git repo, so clean should fail
        assert!(manager.sanitize().is_err());
    }

    #[test]
    fn test_find_forge_root_fallback() {
        let temp = tempdir().unwrap();
        let forge_dir = temp.path().join("forge");
        let registry_dir = forge_dir.join("registry");
        std::fs::create_dir_all(&registry_dir).unwrap();

        let sub_dir = temp.path().join("a/b/c");
        std::fs::create_dir_all(&sub_dir).unwrap();

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&sub_dir).unwrap();
        
        let root = WorkspaceManager::find_forge_root();
        
        std::env::set_current_dir(original_dir).unwrap();

        let root_canonical = std::fs::canonicalize(root).unwrap();
        let temp_canonical = std::fs::canonicalize(temp.path()).unwrap();
        
        assert_eq!(root_canonical, temp_canonical);
    }

    #[test]
    fn test_find_forge_root_final_fallback() {
        let temp = tempdir().unwrap();
        let sub_dir = temp.path().join("no_forge_here");
        std::fs::create_dir_all(&sub_dir).unwrap();

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&sub_dir).unwrap();
        
        let root = WorkspaceManager::find_forge_root();
        
        std::env::set_current_dir(original_dir).unwrap();

        let root_canonical = std::fs::canonicalize(root).unwrap();
        let sub_dir_canonical = std::fs::canonicalize(sub_dir).unwrap();
        
        assert_eq!(root_canonical, sub_dir_canonical);
    }

    #[test]
    fn test_find_forge_root_git_success() {
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        
        Command::new("git")
            .arg("init")
            .current_dir(repo_dir)
            .output()
            .unwrap();
            
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(repo_dir).unwrap();
        
        let root = WorkspaceManager::find_forge_root();
        
        std::env::set_current_dir(original_dir).unwrap();
        
        let root_canonical = std::fs::canonicalize(root).unwrap();
        let repo_canonical = std::fs::canonicalize(repo_dir).unwrap();
        
        assert_eq!(root_canonical, repo_canonical);
    }

    #[test]
    fn test_find_forge_root_git_no_parent() {
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        
        // Create a mock git script that returns something without a parent (like "")
        let bin_dir = repo_dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let git_path = bin_dir.join("git");
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&git_path, "#!/bin/sh\necho \"\"").unwrap();
            let mut perms = std::fs::metadata(&git_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&git_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        
        unsafe { std::env::set_var("PATH", new_path); }
        
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(repo_dir).unwrap();
        
        // This should fall back to upward search because git returns empty string (no parent)
        let root = WorkspaceManager::find_forge_root();
        
        std::env::set_current_dir(original_dir).unwrap();
        unsafe { std::env::set_var("PATH", old_path); }
        
        assert!(root.exists());
    }
}