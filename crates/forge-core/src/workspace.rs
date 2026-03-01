use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};
use std::process::Command;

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
        self.with_git_lock(|| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&self.repo_path)
                .arg("worktree")
                .arg("add")
                .arg("-B")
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
        })
    }

    pub fn remove_worktree<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        self.with_git_lock(|| {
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
        })
    }

    pub fn prune_worktree_safe<P: AsRef<Path>>(&self, path: P, main_branch: &str) -> Result<()> {
        let path = path.as_ref();
        if !path.exists() {
            return Err(anyhow!("Worktree path does not exist: {:?}", path));
        }

        // 1. Check for untracked files in the worktree
        if !self.is_path_sanitary(path)? {
            return Err(anyhow!(
                "Worktree at {:?} has untracked files and cannot be safely pruned.",
                path
            ));
        }

        // 2. Identify the branch at the worktree path
        let branch = self.get_worktree_branch(path)?;

        // 3. Verify the branch is merged into main_branch
        if !self.is_branch_merged(&branch, main_branch)? {
            return Err(anyhow!(
                "Branch '{}' at {:?} is not merged into '{}' and cannot be safely pruned.",
                branch,
                path,
                main_branch
            ));
        }

        // 4. Remove the worktree
        self.remove_worktree(path)
    }

    fn is_path_sanitary<P: AsRef<Path>>(&self, path: P) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .arg("ls-files")
            .arg("--others")
            .arg("--exclude-standard")
            .output()?;

        if !output.status.success() {
            // If it's not a git repo/worktree, it might fail, but we should treat it as an error
            return Err(anyhow!(
                "Failed to check workspace sanity at {:?}: {}",
                path.as_ref(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let untracked_files: Vec<&str> = stdout
            .lines()
            .filter(|line| !line.ends_with(".log"))
            .collect();

        Ok(untracked_files.is_empty())
    }

    fn get_worktree_branch<P: AsRef<Path>>(&self, path: P) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .arg("rev-parse")
            .arg("--abbrev-ref")
            .arg("HEAD")
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to get branch for worktree at {:?}: {}",
                path.as_ref(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn is_branch_merged(&self, branch: &str, main_branch: &str) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("merge-base")
            .arg("--is-ancestor")
            .arg(branch)
            .arg(main_branch)
            .output()?;

        // git merge-base --is-ancestor returns 0 if true, 1 if false
        Ok(output.status.success())
    }

    fn with_git_lock<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce() -> Result<T>,
    {
        use fs2::FileExt;
        use std::fs::OpenOptions;

        // Try to find the common git directory to place the lock
        let mut git_dir = self.repo_path.join(".git");

        if git_dir.is_file() {
            // It's a worktree, find the common dir
            if let Ok(output) = Command::new("git")
                .arg("-C")
                .arg(&self.repo_path)
                .arg("rev-parse")
                .arg("--git-common-dir")
                .output()
                && output.status.success()
            {
                let dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let common_dir = PathBuf::from(dir);
                if common_dir.exists() {
                    git_dir = common_dir;
                }
            }
        }

        if !git_dir.exists() {
            // Not a git repo or couldn't find git dir, just execute without lock
            return f();
        }

        let lock_file_path = git_dir.join("forge_git.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_file_path)?;

        file.lock_exclusive()?;
        let result = f();
        let _ = file.unlock();
        result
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

    pub fn commit_file<P: AsRef<Path>>(&self, file_path: P, message: &str) -> Result<()> {
        // 1. Check if git is available and repo exists
        if !self.repo_path.join(".git").exists() && !self.repo_path.join(".git").is_file() {
            // Not a git repository, skip gracefully
            return Ok(());
        }

        let file_path = file_path.as_ref();

        // 2. Check for changes
        let status = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("diff")
            .arg("--quiet")
            .arg(file_path)
            .status();

        // If status is success (0), it means no changes (diff is empty).
        // If status is not success (1), it means there are changes.
        // We also need to check if the file is untracked.
        let is_changed = match status {
            Ok(s) => !s.success(),
            Err(_) => false,
        };

        // Check if untracked
        let is_untracked = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("ls-files")
            .arg("--error-unmatch")
            .arg(file_path)
            .output()
            .map(|o| !o.status.success())
            .unwrap_or(false);

        if !is_changed && !is_untracked {
            return Ok(());
        }

        self.with_git_lock(|| {
            // 3. Stage the file
            let add_output = Command::new("git")
                .arg("-C")
                .arg(&self.repo_path)
                .arg("add")
                .arg(file_path)
                .output()?;

            if !add_output.status.success() {
                return Err(anyhow!(
                    "Failed to add file: {}",
                    String::from_utf8_lossy(&add_output.stderr)
                ));
            }

            // 4. Commit
            let commit_output = Command::new("git")
                .arg("-C")
                .arg(&self.repo_path)
                .arg("commit")
                .arg("-m")
                .arg(message)
                .output()?;

            if !commit_output.status.success() {
                // Check if it failed because there was nothing to commit (race condition or something)
                let stderr = String::from_utf8_lossy(&commit_output.stderr);
                if stderr.contains("nothing to commit") {
                    return Ok(());
                }
                return Err(anyhow!("Failed to commit: {}", stderr));
            }

            Ok(())
        })
    }

    pub fn find_forge_root() -> PathBuf {
        let start_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        // 1. Search upwards for "forge/registry" directory
        let mut curr = start_path.clone();
        loop {
            if curr.join("forge/registry").is_dir() {
                return curr;
            }
            if let Some(parent) = curr.parent() {
                curr = parent.to_path_buf();
            } else {
                break;
            }
        }

        // 2. Try to find the root via git
        if let Some(root) = Self::find_git_root_from(&start_path)
            && root.exists()
        {
            return std::fs::canonicalize(root).unwrap_or_else(|_| PathBuf::from("."));
        }

        start_path
    }

    pub fn find_git_root_from(start_path: &Path) -> Option<PathBuf> {
        let mut curr = if start_path.is_file() {
            start_path.parent()?.to_path_buf()
        } else {
            start_path.to_path_buf()
        };

        loop {
            if curr.join(".git").exists() {
                return Some(curr);
            }
            if !curr.pop() {
                break;
            }
        }

        // Also try git rev-parse if .git is not found (e.g. worktree with .git file, or weird setup)
        if let Ok(output) = Command::new("git")
            .arg("-C")
            .arg(start_path)
            .arg("rev-parse")
            .arg("--show-toplevel")
            .output()
            && output.status.success()
        {
            let root_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let root_path = PathBuf::from(root_str);
            return Some(root_path);
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::SERIAL_TEST;
    use std::process::Command;
    use tempfile::tempdir;

    #[test]
    fn test_add_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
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
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());
        manager.add_worktree("test-branch", &worktree_path).unwrap();

        assert!(worktree_path.exists());
        assert!(worktree_path.join(".git").exists());
    }

    #[test]
    fn test_remove_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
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
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());
        manager
            .add_worktree("test-branch-2", &worktree_path)
            .unwrap();
        assert!(worktree_path.exists());

        manager.remove_worktree(&worktree_path).unwrap();
        assert!(!worktree_path.exists());
    }

    #[test]
    fn test_add_worktree_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let repo_dir = tempdir().unwrap();
        // Not a git repo
        let manager = WorkspaceManager::new(repo_dir.path());
        let res = manager.add_worktree("branch", repo_dir.path().join("wt"));
        assert!(res.is_err());
    }

    #[test]
    fn test_remove_worktree_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let repo_dir = tempdir().unwrap();
        // Not a git repo
        let manager = WorkspaceManager::new(repo_dir.path());
        let res = manager.remove_worktree(repo_dir.path().join("nonexistent"));
        assert!(res.is_err());
    }

    #[test]
    fn test_workspace_sanitization() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let repo_dir = tempdir().unwrap();
        // Initialize a dummy git repo
        Command::new("git")
            .arg("init")
            .arg(repo_dir.path())
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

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
        let _guard = SERIAL_TEST.lock().unwrap();
        let repo_dir = tempdir().unwrap();
        // Initialize a dummy git repo
        Command::new("git")
            .arg("init")
            .arg(repo_dir.path())
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir.path())
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir.path());

        // Sanitary, so ready for review
        assert!(manager.verify_review_readiness().is_ok());

        // Create an untracked file
        std::fs::write(repo_dir.path().join("untracked.txt"), "hello").unwrap();

        // Not sanitary, so should fail readiness check
        let result = manager.verify_review_readiness();
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Workspace is not sanitary")
        );
    }

    #[test]
    fn test_is_sanitary_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let sub = temp.path().join("no_git");
        std::fs::create_dir(&sub).unwrap();
        let manager = WorkspaceManager::new(&sub);
        assert!(manager.is_sanitary().is_err());
    }

    #[test]
    fn test_sanitize_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let sub = temp.path().join("no_git");
        std::fs::create_dir(&sub).unwrap();
        let manager = WorkspaceManager::new(&sub);
        assert!(manager.sanitize().is_err());
    }

    #[test]
    fn test_find_git_root_from_fail() {
        let temp = tempfile::tempdir().unwrap();
        // On macOS /private/var/... might eventually hit / and fail
        assert!(WorkspaceManager::find_git_root_from(temp.path()).is_none());
    }

    #[test]
    fn test_commit_file_no_git() {
        let temp = tempdir().unwrap();
        // workspace_manager.repo_path must NOT be a git repo
        let manager = WorkspaceManager::new(temp.path());
        let file_path = temp.path().join("test.txt");
        std::fs::write(&file_path, "content").unwrap();
        // Should return Ok(()) (graceful skip) if not a repo
        let res = manager.commit_file(&file_path, "msg");
        assert!(res.is_ok());
    }

    #[test]
    fn test_commit_file_add_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        Command::new("git")
            .arg("init")
            .current_dir(repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.name", "Test"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir);
        // Path that doesn't exist to make git add fail
        let file_path = repo_dir.join("missing.txt");
        let res = manager.commit_file(&file_path, "msg");
        assert!(res.is_err());
    }

    #[test]
    fn test_commit_file_no_changes() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        Command::new("git")
            .arg("init")
            .current_dir(repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.name", "Test"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir);
        let file_path = repo_dir.join("test.txt");
        std::fs::write(&file_path, "content").unwrap();

        // First commit
        manager.commit_file(&file_path, "first").unwrap();

        // Second commit with NO changes
        let res = manager.commit_file(&file_path, "second");
        assert!(res.is_ok()); // Should return Ok(()) early
    }

    #[test]
    fn test_get_worktree_branch_not_found() {
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        // Not a git repo
        assert!(manager.get_worktree_branch(temp.path()).is_err());
    }

    #[test]
    fn test_commit_file_final_commit_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        Command::new("git")
            .arg("init")
            .current_dir(repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.name", "Test"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir);
        let file_path = repo_dir.join("test.txt");
        std::fs::write(&file_path, "content").unwrap();

        // We can make git commit fail by removing the index or similar,
        // but easier is to use a commit message that is empty if --allow-empty-message is not used.
        // Actually, git commit with empty message fails by default.
        let res = manager.commit_file(&file_path, "");
        assert!(res.is_err());
    }

    #[test]
    fn test_remove_worktree_git_fail() {
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        // Path that is not a worktree
        assert!(manager.remove_worktree(temp.path()).is_err());
    }

    #[test]
    fn test_is_sanitary_git_fail() {
        let temp = tempdir().unwrap();
        // Not a git repo
        let manager = WorkspaceManager::new(temp.path());
        assert!(manager.is_sanitary().is_err());
    }

    #[test]
    fn test_commit_file_no_changes_early_return() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        Command::new("git")
            .arg("init")
            .current_dir(repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "user.name", "Test"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(repo_dir);
        let file_path = repo_dir.join("existing.txt");
        std::fs::write(&file_path, "same content").unwrap();
        manager.commit_file(&file_path, "first").unwrap();

        // This time, it should hit the "status.success()" early return after git diff
        let res = manager.commit_file(&file_path, "no-op");
        assert!(res.is_ok());
    }

    #[test]
    fn test_find_forge_root_fallback() {
        let _guard = SERIAL_TEST.lock().unwrap();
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
        let _guard = SERIAL_TEST.lock().unwrap();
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
        let _guard = SERIAL_TEST.lock().unwrap();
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
    fn test_add_worktree_concurrency() {
        let _guard = SERIAL_TEST.lock().unwrap();
        use std::sync::{Arc, Barrier};
        use std::thread;

        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = Arc::new(WorkspaceManager::new(&repo_dir));
        let num_threads = 10;
        let barrier = Arc::new(Barrier::new(num_threads));
        let mut handles = vec![];

        for i in 0..num_threads {
            let m = manager.clone();
            let b = barrier.clone();
            let wt_path = temp.path().join(format!("wt-{}", i));
            let branch = format!("branch-{}", i);
            handles.push(thread::spawn(move || {
                b.wait();
                m.add_worktree(&branch, wt_path)
            }));
        }

        let mut errors = 0;
        for handle in handles {
            if let Err(e) = handle.join().unwrap() {
                println!("Concurrency error: {}", e);
                errors += 1;
            }
        }

        assert_eq!(errors, 0, "Concurrent worktree additions failed");
    }

    #[test]
    fn test_add_worktree_from_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree1_dir = temp.path().join("wt1");
        let worktree2_dir = temp.path().join("wt2");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args([
                "worktree",
                "add",
                "-b",
                "branch1",
                worktree1_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        // Now use WorkspaceManager FROM worktree1 to create worktree2
        let manager = WorkspaceManager::new(&worktree1_dir);
        manager.add_worktree("branch2", &worktree2_dir).unwrap();

        assert!(worktree2_dir.exists());
        assert!(worktree2_dir.join(".git").exists());
    }

    #[test]
    fn test_find_forge_root_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree_dir = temp.path().join("worktree");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args([
                "worktree",
                "add",
                "-b",
                "test-worktree",
                worktree_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&worktree_dir).unwrap();

        let root = WorkspaceManager::find_forge_root();

        std::env::set_current_dir(original_dir).unwrap();

        let root_canonical = std::fs::canonicalize(root).unwrap();
        let worktree_canonical = std::fs::canonicalize(worktree_dir).unwrap();

        assert_eq!(
            root_canonical, worktree_canonical,
            "Should return worktree root, not repo root"
        );
    }

    #[test]
    fn test_is_path_sanitary_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().join("not_git");
        std::fs::create_dir(&path).unwrap();
        let manager = WorkspaceManager::new(temp.path());
        let res = manager.is_path_sanitary(&path);
        assert!(res.is_err());
    }

    #[test]
    fn test_with_git_lock_in_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree_dir = temp.path().join("wt");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args([
                "worktree",
                "add",
                "-b",
                "wt-branch",
                worktree_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(&worktree_dir);
        // This should trigger the 'git_dir.is_file()' branch in with_git_lock
        let res = manager.with_git_lock(|| Ok(()));
        assert!(res.is_ok());
    }

    #[test]
    fn test_with_git_lock_no_git() {
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        let res = manager.with_git_lock(|| Ok(()));
        assert!(res.is_ok());
    }

    #[test]
    fn test_get_worktree_branch_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf().join("not_a_worktree");
        std::fs::create_dir(&path).unwrap();
        let manager = WorkspaceManager::new(temp.path());
        let res = manager.get_worktree_branch(&path);
        assert!(res.is_err());
    }

    #[test]
    fn test_get_worktree_branch_git_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf().join("empty_git");
        std::fs::create_dir(&path).unwrap();
        // Initialize git but NO commits, so HEAD doesn't exist
        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        let manager = WorkspaceManager::new(temp.path());
        let res = manager.get_worktree_branch(&path);
        assert!(res.is_err());
    }

    #[test]
    fn test_find_forge_root_git_no_parent() {
        let _guard = SERIAL_TEST.lock().unwrap();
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

        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(repo_dir).unwrap();

        // This should fall back to upward search because git returns empty string (no parent)
        let root = WorkspaceManager::find_forge_root();

        std::env::set_current_dir(original_dir).unwrap();
        unsafe {
            std::env::set_var("PATH", old_path);
        }

        assert!(root.exists());
    }

    #[test]
    fn test_prune_worktree_safe_success() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree_dir = temp.path().join("wt");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(&repo_dir);
        manager.add_worktree("feature", &worktree_dir).unwrap();

        // Commit something in the worktree
        Command::new("git")
            .arg("-C")
            .arg(&worktree_dir)
            .args(["commit", "--allow-empty", "-m", "feature commit"])
            .output()
            .unwrap();

        // Merge feature into master (or main)
        // Note: git init creates 'master' or 'main' depending on config. Let's find out what it is.
        let main_branch = String::from_utf8_lossy(
            &Command::new("git")
                .arg("-C")
                .arg(&repo_dir)
                .args(["rev-parse", "--abbrev-ref", "HEAD"])
                .output()
                .unwrap()
                .stdout,
        )
        .trim()
        .to_string();

        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["merge", "feature"])
            .output()
            .unwrap();

        // Now prune safely
        manager
            .prune_worktree_safe(&worktree_dir, &main_branch)
            .expect("Safe prune failed");

        assert!(!worktree_dir.exists());
    }

    #[test]
    fn test_prune_worktree_safe_untracked_files() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree_dir = temp.path().join("wt");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(&repo_dir);
        manager.add_worktree("feature", &worktree_dir).unwrap();

        // Create untracked file
        std::fs::write(worktree_dir.join("untracked.txt"), "hello").unwrap();

        let main_branch = String::from_utf8_lossy(
            &Command::new("git")
                .arg("-C")
                .arg(&repo_dir)
                .args(["rev-parse", "--abbrev-ref", "HEAD"])
                .output()
                .unwrap()
                .stdout,
        )
        .trim()
        .to_string();

        // Should fail because of untracked files
        let result = manager.prune_worktree_safe(&worktree_dir, &main_branch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("untracked files"));

        assert!(worktree_dir.exists());
    }

    #[test]
    fn test_prune_worktree_safe_not_merged() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree_dir = temp.path().join("wt");
        std::fs::create_dir_all(&repo_dir).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&repo_dir)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let manager = WorkspaceManager::new(&repo_dir);
        manager.add_worktree("feature", &worktree_dir).unwrap();

        // Commit something in the worktree BUT don't merge it
        Command::new("git")
            .arg("-C")
            .arg(&worktree_dir)
            .args(["commit", "--allow-empty", "-m", "feature commit"])
            .output()
            .unwrap();

        let main_branch = String::from_utf8_lossy(
            &Command::new("git")
                .arg("-C")
                .arg(&repo_dir)
                .args(["rev-parse", "--abbrev-ref", "HEAD"])
                .output()
                .unwrap()
                .stdout,
        )
        .trim()
        .to_string();

        // Should fail because it's not merged
        let result = manager.prune_worktree_safe(&worktree_dir, &main_branch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not merged"));

        assert!(worktree_dir.exists());
    }
}
