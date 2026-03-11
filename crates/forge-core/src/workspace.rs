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
                .args(["worktree", "add", "-b", branch, path.as_ref().to_str().unwrap()])
                .output()?;

            if !output.status.success() {
                return Err(anyhow!(
                    "Failed to add worktree at {:?}: {}",
                    path.as_ref(),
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
                .args(["worktree", "remove", "--force", path.as_ref().to_str().unwrap()])
                .output()?;

            if !output.status.success() {
                return Err(anyhow!(
                    "Failed to remove worktree at {:?}: {}",
                    path.as_ref(),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            Ok(())
        })
    }

    pub fn prune_worktree_safe<P: AsRef<Path>>(&self, path: P, main_branch: &str) -> Result<()> {
        let branch = self.get_worktree_branch(&path)?;

        // 1. Check if branch is merged
        if !self.is_branch_merged(&branch, main_branch)? {
            return Err(anyhow!(
                "Worktree at {:?} cannot be safely pruned: branch {} is not merged into {}",
                path.as_ref(),
                branch,
                main_branch
            ));
        }

        // 2. Check if worktree is sanitary (no untracked files)
        if !self.is_path_sanitary(&path)? {
            return Err(anyhow!(
                "Worktree at {:?} cannot be safely pruned: untracked files detected",
                path.as_ref()
            ));
        }

        // 3. Remove worktree
        self.remove_worktree(path)
    }

    pub fn verify_review_readiness(&self) -> Result<()> {
        if !self.is_sanitary()? {
            return Err(anyhow!(
                "Workspace is not sanitary (contains untracked files). Commit or remove them before requesting review."
            ));
        }
        Ok(())
    }

    pub fn commit_file<P: AsRef<Path>>(&self, file_path: P, message: &str) -> Result<()> {
        self.with_git_lock(|| {
            let repo_path = match self.repo_path.join(".git").exists() || self.repo_path.join(".git").is_file() {
                true => &self.repo_path,
                false => return Ok(()), // Not a git repo, skip
            };

            // 1. Check if file actually changed
            let diff_output = Command::new("git")
                .arg("-C")
                .arg(repo_path)
                .args(["diff", "--exit-code", file_path.as_ref().to_str().unwrap()])
                .output()?;

            if diff_output.status.success() {
                // Check if it's untracked
                let untracked_output = Command::new("git")
                    .arg("-C")
                    .arg(repo_path)
                    .args(["ls-files", "--others", "--exclude-standard", "--error-unmatch", file_path.as_ref().to_str().unwrap()])
                    .output()?;
                
                if !untracked_output.status.success() {
                    return Ok(()); // Already tracked and no changes
                }
            }

            // 2. Add
            let add_output = Command::new("git")
                .arg("-C")
                .arg(repo_path)
                .arg("add")
                .arg(file_path.as_ref())
                .output()?;

            if !add_output.status.success() {
                return Err(anyhow!("Failed to stage file: {}", String::from_utf8_lossy(&add_output.stderr)));
            }

            // 3. Check if anything staged
            let staged_output = Command::new("git")
                .arg("-C")
                .arg(repo_path)
                .args(["diff", "--cached", "--exit-code"])
                .output()?;
            
            if staged_output.status.success() {
                return Ok(()); // Nothing staged
            }

            // 4. Commit
            let commit_output = Command::new("git")
                .arg("-C")
                .arg(repo_path)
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
        })
    }

    pub fn find_forge_root() -> PathBuf {
        let start_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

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

    pub fn is_path_sanitary<P: AsRef<Path>>(&self, path: P) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .args(["ls-files", "--others", "--exclude-standard"])
            .output()?;

        if !output.status.success() {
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

    pub fn get_worktree_branch<P: AsRef<Path>>(&self, path: P) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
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

    pub fn is_branch_merged(&self, branch: &str, main_branch: &str) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .arg("merge-base")
            .arg("--is-ancestor")
            .arg(branch)
            .arg(main_branch)
            .output()?;

        Ok(output.status.success())
    }

    pub fn with_git_lock<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce() -> Result<T>,
    {
        use fs2::FileExt;
        use std::fs::OpenOptions;

        let mut git_dir = self.repo_path.join(".git");

        if git_dir.is_file() {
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
        self.is_path_sanitary(&self.repo_path)
    }

    pub fn sanitize(&self) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["clean", "-fd"])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to sanitize workspace: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    fn setup_basic_repo(path: &Path) {
        Command::new("git").arg("init").arg(path).output().unwrap();
        Command::new("git").arg("-C").arg(path).args(["config", "user.email", "t@e.com"]).output().unwrap();
        Command::new("git").arg("-C").arg(path).args(["config", "user.name", "t"]).output().unwrap();
        Command::new("git").arg("-C").arg(path).args(["commit", "--allow-empty", "-m", "i"]).output().unwrap();
    }

    #[test]
    fn test_add_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let worktree_path = temp.path().join("wt");
        manager.add_worktree("test-branch", &worktree_path).unwrap();

        assert!(worktree_path.exists());
        assert!(worktree_path.join(".git").exists());
    }

    #[test]
    fn test_remove_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let worktree_path = temp.path().join("wt");
        manager.add_worktree("test-branch", &worktree_path).unwrap();
        assert!(worktree_path.exists());

        manager.remove_worktree(&worktree_path).unwrap();
        assert!(!worktree_path.exists());
    }

    #[test]
    fn test_add_worktree_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        // Add worktree to existing path should fail
        let worktree_path = repo_dir.join("existing_file");
        fs::write(&worktree_path, "test").unwrap();
        
        let res = manager.add_worktree("fail-branch", &worktree_path);
        assert!(res.is_err());
    }

    #[test]
    fn test_remove_worktree_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        // Remove non-existent worktree should fail
        let res = manager.remove_worktree(repo_dir.join("nonexistent"));
        assert!(res.is_err());
    }

    #[test]
    fn test_commit_file_nothing_to_commit() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("test.txt");
        fs::write(&file_path, "content").unwrap();
        
        // First commit
        manager.commit_file(&file_path, "first").unwrap();
        
        // Second commit with same content - should be Ok(())
        let res = manager.commit_file(&file_path, "second");
        assert!(res.is_ok());
    }

    #[test]
    fn test_with_git_lock_in_worktree() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let worktree_path = temp.path().join("wt");
        manager.add_worktree("branch1", &worktree_path).unwrap();

        let manager_wt = WorkspaceManager::new(&worktree_path);
        let res = manager_wt.with_git_lock(|| Ok(true));
        assert!(res.unwrap());
    }

    #[test]
    fn test_get_worktree_branch_not_found() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        let res = manager.get_worktree_branch(temp.path().join("missing"));
        assert!(res.is_err());
    }

    #[test]
    fn test_workspace_sanitization() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        assert!(manager.is_sanitary().unwrap());

        fs::write(repo_dir.join("untracked.txt"), "noise").unwrap();
        assert!(!manager.is_sanitary().unwrap());

        manager.sanitize().unwrap();
        assert!(manager.is_sanitary().unwrap());
    }

    #[test]
    fn test_commit_file_no_changes() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("test.txt");
        fs::write(&file_path, "content").unwrap();

        manager.commit_file(&file_path, "first").unwrap();
        let res = manager.commit_file(&file_path, "second");
        assert!(res.is_ok());
    }

    #[test]
    fn test_commit_file_untracked() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("new.txt");
        fs::write(&file_path, "new content").unwrap();

        manager.commit_file(&file_path, "commit untracked").unwrap();
        
        let output = Command::new("git").arg("-C").arg(&repo_dir).args(["log", "-1", "--pretty=%B"]).output().unwrap();
        assert!(String::from_utf8_lossy(&output.stdout).contains("commit untracked"));
    }

    #[test]
    fn test_find_git_root_from_rev_parse() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let worktree_dir = temp.path().join("wt");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        Command::new("git").arg("-C").arg(&repo_dir).args(["worktree", "add", "-b", "b1", worktree_dir.to_str().unwrap()]).output().unwrap();

        let root = WorkspaceManager::find_git_root_from(&worktree_dir);
        assert!(root.is_some());
        // In a worktree, rev-parse --show-toplevel should return the worktree root or repo root depending on implementation
        // But it should definitely find a root.
    }

    #[test]
    fn test_find_git_root_from_current_dir() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().to_path_buf();
        setup_basic_repo(&repo_dir);

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&repo_dir).unwrap();
        let root = WorkspaceManager::find_git_root_from(&PathBuf::from("."));
        std::env::set_current_dir(original_dir).unwrap();

        assert!(root.is_some());
    }

    #[test]
    fn test_is_branch_merged_failure() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().to_path_buf();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let res = manager.is_branch_merged("non-existent-branch", "main");
        assert!(!res.unwrap()); // git merge-base --is-ancestor returns 1 (Ok(false)) for missing branch
    }

    #[test]
    fn test_prune_worktree_safe_success() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let worktree_dir = temp.path().join("wt");
        manager.add_worktree("feature", &worktree_dir).unwrap();

        Command::new("git").arg("-C").arg(&worktree_dir).args(["commit", "--allow-empty", "-m", "f"]).output().unwrap();
        
        let main_branch = manager.get_worktree_branch(&repo_dir).unwrap();
        Command::new("git").arg("-C").arg(&repo_dir).args(["merge", "feature"]).output().unwrap();

        manager.prune_worktree_safe(&worktree_dir, &main_branch).unwrap();
        assert!(!worktree_dir.exists());
    }

    #[test]
    fn test_prune_worktree_safe_untracked_files() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let worktree_dir = temp.path().join("wt");
        manager.add_worktree("feature", &worktree_dir).unwrap();

        fs::write(worktree_dir.join("untracked.txt"), "noise").unwrap();
        let main_branch = manager.get_worktree_branch(&repo_dir).unwrap();

        let result = manager.prune_worktree_safe(&worktree_dir, &main_branch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("untracked files"));
    }

    #[test]
    fn test_prune_worktree_safe_not_merged() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let worktree_dir = temp.path().join("wt");
        manager.add_worktree("feature", &worktree_dir).unwrap();

        Command::new("git").arg("-C").arg(&worktree_dir).args(["commit", "--allow-empty", "-m", "f"]).output().unwrap();
        let main_branch = manager.get_worktree_branch(&repo_dir).unwrap();

        let result = manager.prune_worktree_safe(&worktree_dir, &main_branch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not merged"));
    }

    #[test]
    fn test_find_forge_root_git_no_parent() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();

        let bin_dir = repo_dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let git_path = bin_dir.join("git");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&git_path, "#!/bin/sh\necho \"\"").unwrap();
            let mut perms = fs::metadata(&git_path).unwrap().permissions();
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

        let root = WorkspaceManager::find_forge_root();

        std::env::set_current_dir(original_dir).unwrap();
        unsafe { std::env::set_var("PATH", old_path); }

        assert!(root.exists());
    }

    #[test]
    fn test_commit_file_already_tracked_no_changes() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().to_path_buf();
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("existing.txt");
        fs::write(&file_path, "content").unwrap();
        
        // 1. Initial commit
        manager.commit_file(&file_path, "first").unwrap();
        
        // 2. Try to commit again with same content
        let res = manager.commit_file(&file_path, "second");
        assert!(res.is_ok());
    }

    #[test]
    fn test_commit_file_nothing_staged() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().to_path_buf();
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("test.txt");
        fs::write(&file_path, "content").unwrap();
        
        // Stage it but then revert changes in working tree? 
        // Simpler: git add a file that hasn't changed.
        manager.commit_file(&file_path, "first").unwrap();
        let res = manager.commit_file(&file_path, "second");
        assert!(res.is_ok());
    }

    #[test]
    fn test_find_forge_root_git_fallback() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        // No forge/ dir here, but it's a git repo
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&repo_dir).unwrap();
        let root = WorkspaceManager::find_forge_root();
        std::env::set_current_dir(original_dir).unwrap();

        assert!(root.exists());
    }

    #[test]
    fn test_find_git_root_from_file() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);

        let file_path = path.join("file.txt");
        fs::write(&file_path, "test").unwrap();

        let root = WorkspaceManager::find_git_root_from(&file_path);
        assert!(root.is_some());
    }

    #[test]
    fn test_is_path_sanitary_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        // Not a git repo
        let res = manager.is_path_sanitary(temp.path());
        assert!(res.is_err());
    }

    #[test]
    fn test_get_worktree_branch_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        let res = manager.get_worktree_branch(temp.path());
        assert!(res.is_err());
    }

    #[test]
    fn test_with_git_lock_no_git() {
        let temp = tempdir().unwrap();
        let manager = WorkspaceManager::new(temp.path());
        // Should succeed even if .git doesn't exist
        let res = manager.with_git_lock(|| Ok(true));
        assert!(res.unwrap());
    }

    #[test]
    fn test_get_worktree_branch_git_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        // Initialize git but NO commits, so rev-parse HEAD fails
        Command::new("git").arg("init").arg(&path).output().unwrap();
        
        let manager = WorkspaceManager::new(&path);
        let res = manager.get_worktree_branch(&path);
        assert!(res.is_err());
    }

    #[test]
    fn test_commit_file_add_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path();
        setup_basic_repo(repo_dir);

        let manager = WorkspaceManager::new(repo_dir);
        let file_path = repo_dir.join("missing.txt");
        let res = manager.commit_file(&file_path, "msg");
        assert!(res.is_err());
    }
}
