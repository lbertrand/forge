use anyhow::{Result, anyhow};
use once_cell::sync::Lazy;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

static GIT_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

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
                .args([
                    "worktree",
                    "add",
                    "-b",
                    branch,
                    path.as_ref().to_str().unwrap(),
                ])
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
                .args([
                    "worktree",
                    "remove",
                    "--force",
                    path.as_ref().to_str().unwrap(),
                ])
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
        let full_path = self.repo_path.join(path);

        // 1. Check if merged
        let branch = self.get_worktree_branch(&full_path)?;
        if !self.is_branch_merged(&branch, main_branch)? {
            anyhow::bail!("Branch {} is not merged into {}", branch, main_branch);
        }

        // 2. Check for untracked files
        if !self.is_path_sanitary(&full_path)? {
            anyhow::bail!("Worktree {} has untracked files", path.display());
        }

        // 3. Remove
        self.remove_worktree(path)
    }

    pub fn verify_review_readiness(&self) -> Result<()> {
        if !self.is_sanitary()? {
            return Err(anyhow!(
                "Workspace is not sanitary (untracked files present). Please clean up or commit all changes before requesting review."
            ));
        }
        Ok(())
    }

    pub fn commit_file<P: AsRef<Path>>(&self, file_path: P, message: &str) -> Result<()> {
        self.with_git_lock(|| self.commit_file_internal(file_path.as_ref(), message))
    }

    fn commit_file_internal(&self, file_path: &Path, message: &str) -> Result<()> {
        let repo_path = &self.repo_path;

        // 1. Verify it's a git repo
        let git_check = Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["rev-parse", "--is-inside-work-tree"])
            .output();

        if git_check.is_err() || !git_check.unwrap().status.success() {
            return Ok(()); // Not a git repo, skip
        }

        // 2. Add file
        let add_output = Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .arg("add")
            .arg(file_path)
            .output()?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage file: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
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
            return self.handle_commit_error(&stderr);
        }

        Ok(())
    }

    fn handle_commit_error(&self, stderr: &str) -> Result<()> {
        if stderr.contains("nothing to commit") {
            return Ok(());
        }
        Err(anyhow!("Failed to commit: {}", stderr))
    }

    pub fn find_forge_root() -> PathBuf {
        let start_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut curr = Some(start_path.as_path());

        while let Some(path) = curr {
            if path.join("forge").is_dir() {
                return path.to_path_buf();
            }
            curr = path.parent();
        }

        // Fallback: check if we are in a git repo and use its root
        if let Some(git_root) = Self::find_git_root_from(&start_path) {
            return git_root;
        }

        start_path.to_path_buf()
    }

    pub fn find_git_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .ok()?;

        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Some(PathBuf::from(path_str));
        }

        // Manual search fallback
        let mut curr = Some(path.as_ref());
        while let Some(path) = curr {
            if path.join(".git").exists() {
                return Some(path.to_path_buf());
            }
            curr = path.parent();
        }
        None
    }

    pub fn is_path_sanitary<P: AsRef<Path>>(&self, path: P) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .args(["status", "--porcelain"])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to check path sanitation: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(output.stdout.is_empty())
    }

    pub fn get_worktree_branch<P: AsRef<Path>>(&self, path: P) -> Result<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path.as_ref())
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to get branch for {}: {}",
                path.as_ref().display(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn is_branch_merged(&self, branch: &str, target: &str) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo_path)
            .args(["merge-base", "--is-ancestor", branch, target])
            .output()?;

        Ok(output.status.success())
    }

    pub fn with_git_lock<F, R>(&self, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        let _guard = GIT_LOCK.lock().unwrap();
        f()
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
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.email", "t@e.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.name", "t"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output()
            .unwrap();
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

        // Use a hook that un-stages everything AND echoes the magic string to stderr
        let hooks_dir = repo_dir.join(".git/hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        let hook_path = hooks_dir.join("pre-commit");
        fs::write(
            &hook_path,
            "#!/bin/sh\necho \"nothing to commit\" >&2\nexit 1",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&hook_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&hook_path, perms).unwrap();
        }

        fs::write(&file_path, "content v2").unwrap();
        let res = manager.commit_file(&file_path, "should have nothing to commit");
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
        let res: Result<bool> = manager_wt.with_git_lock(|| Ok(true));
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

        let output = Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["log", "-1", "--pretty=%B"])
            .output()
            .unwrap();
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

        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args([
                "worktree",
                "add",
                "-b",
                "b1",
                worktree_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        let root = WorkspaceManager::find_git_root_from(&worktree_dir);
        assert!(root.is_some());
    }

    #[test]
    fn test_find_git_root_from_current_dir() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().to_path_buf();
        setup_basic_repo(&repo_dir);

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&repo_dir).unwrap();
        let root = WorkspaceManager::find_git_root_from(PathBuf::from("."));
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
        assert!(!res.unwrap());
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

        Command::new("git")
            .arg("-C")
            .arg(&worktree_dir)
            .args(["commit", "--allow-empty", "-m", "f"])
            .output()
            .unwrap();

        let main_branch = manager.get_worktree_branch(&repo_dir).unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["merge", "feature"])
            .output()
            .unwrap();

        manager
            .prune_worktree_safe(&worktree_dir, &main_branch)
            .unwrap();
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

        Command::new("git")
            .arg("-C")
            .arg(&worktree_dir)
            .args(["commit", "--allow-empty", "-m", "f"])
            .output()
            .unwrap();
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
            // Simple mock git that returns a dummy toplevel path
            std::fs::write(
                &git_path,
                format!(
                    "#!/bin/sh\nif [ \"$1\" = \"-C\" ]; then echo \"{}\"; else echo \"\"; fi",
                    repo_dir.display()
                ),
            )
            .unwrap();
            let mut perms = fs::metadata(&git_path).unwrap().permissions();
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

        let root = WorkspaceManager::find_forge_root();

        std::env::set_current_dir(original_dir).unwrap();
        unsafe {
            std::env::set_var("PATH", old_path);
        }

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
        let res: Result<bool> = manager.with_git_lock(|| Ok(true));
        assert!(res.unwrap());
    }

    #[test]
    fn test_get_worktree_branch_git_fail() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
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

    #[test]
    fn test_verify_review_readiness_clean() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        assert!(manager.verify_review_readiness().is_ok());
    }

    #[test]
    fn test_verify_review_readiness_dirty() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        fs::write(repo_dir.join("untracked.txt"), "noise").unwrap();
        let manager = WorkspaceManager::new(&repo_dir);
        let res = manager.verify_review_readiness();
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("not sanitary"));
    }

    #[test]
    fn test_commit_file_not_a_git_repo() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let non_git_dir = temp.path().join("not_git");
        fs::create_dir_all(&non_git_dir).unwrap();

        let manager = WorkspaceManager::new(&non_git_dir);
        let file_path = non_git_dir.join("test.txt");
        fs::write(&file_path, "content").unwrap();
        let res = manager.commit_file(&file_path, "msg");
        assert!(res.is_ok());
    }

    #[test]
    fn test_commit_file_modified_file() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("test.txt");
        fs::write(&file_path, "v1").unwrap();
        manager.commit_file(&file_path, "first").unwrap();

        fs::write(&file_path, "v2").unwrap();
        manager.commit_file(&file_path, "second").unwrap();

        let output = Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["log", "--oneline"])
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&output.stdout);
        assert!(log.contains("second"));
    }

    #[test]
    fn test_sanitize_not_a_git_repo() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let non_git_dir = temp.path().join("not_git");
        fs::create_dir_all(&non_git_dir).unwrap();

        let manager = WorkspaceManager::new(&non_git_dir);
        let res = manager.sanitize();
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("Failed to sanitize"));
    }

    #[test]
    fn test_commit_file_nothing_staged_explicit() {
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
    fn test_commit_file_git_failure() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("test.txt");

        // Use a hook that fails to trigger commit failure
        let hooks_dir = repo_dir.join(".git/hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        let hook_path = hooks_dir.join("pre-commit");
        fs::write(&hook_path, "#!/bin/sh\nexit 1").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&hook_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&hook_path, perms).unwrap();
        }

        fs::write(&file_path, "content v2").unwrap();
        let res = manager.commit_file(&file_path, "msg");
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("Failed to commit"));
    }

    #[test]
    fn test_commit_file_nothing_to_commit_logic() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        setup_basic_repo(&repo_dir);

        let manager = WorkspaceManager::new(&repo_dir);
        let file_path = repo_dir.join("test.txt");

        let hooks_dir = repo_dir.join(".git/hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        let hook_path = hooks_dir.join("pre-commit");
        fs::write(&hook_path, "#!/bin/sh\ngit reset HEAD -- .").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&hook_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&hook_path, perms).unwrap();
        }

        fs::write(&file_path, "some content").unwrap();
        let res = manager.commit_file(&file_path, "should have nothing to commit");
        assert!(res.is_ok());
    }

    #[test]
    fn test_find_forge_root_non_git() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let dir = temp.path().join("none");
        fs::create_dir_all(&dir).unwrap();

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(&dir).unwrap();

        // Mock git to fail
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let git_path = bin_dir.join("git");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&git_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = fs::metadata(&git_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&git_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let root = WorkspaceManager::find_forge_root();

        unsafe {
            std::env::set_var("PATH", old_path);
        }
        std::env::set_current_dir(original_dir).unwrap();

        assert!(root.exists());
    }

    #[test]
    fn test_find_git_root_none() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let non_git_dir = temp.path().join("not_git");
        fs::create_dir_all(&non_git_dir).unwrap();

        // Mock git to fail
        let bin_dir = non_git_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let git_path = bin_dir.join("git");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&git_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = fs::metadata(&git_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&git_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let root = WorkspaceManager::find_git_root_from(&non_git_dir);

        unsafe {
            std::env::set_var("PATH", old_path);
        }

        assert!(root.is_none());
    }

    #[test]
    fn test_find_git_root_manual_success() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        let sub_dir = repo_dir.join("sub");
        fs::create_dir_all(&sub_dir).unwrap();
        fs::create_dir_all(repo_dir.join(".git")).unwrap();

        // Mock git to fail so it uses manual fallback
        let bin_dir = sub_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let git_path = bin_dir.join("git");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&git_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = fs::metadata(&git_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&git_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let root = WorkspaceManager::find_git_root_from(&sub_dir);

        unsafe {
            std::env::set_var("PATH", old_path);
        }

        assert!(root.is_some());
        assert_eq!(
            root.unwrap().canonicalize().unwrap(),
            repo_dir.canonicalize().unwrap()
        );
    }
}
