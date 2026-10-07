pub mod discovery;
pub mod git;
pub mod sanitization;

#[cfg(test)]
mod runner_contract_tests;
#[cfg(test)]
pub mod tests;

use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use self::discovery::PathDiscovery;
use self::git::GitManager;
use self::sanitization::{GitRunner, Sanitizer};

static GIT_LOCK: std::sync::LazyLock<Mutex<()>> = std::sync::LazyLock::new(|| Mutex::new(()));

pub struct WorkspaceManager {
    repo_path: PathBuf,
    git: GitManager,
}

impl WorkspaceManager {
    pub fn new<P: AsRef<Path>>(repo_path: P) -> Self {
        let repo_path = repo_path.as_ref().to_path_buf();
        Self {
            repo_path: repo_path.clone(),
            git: GitManager::new(repo_path),
        }
    }

    /// Same as [`Self::new`] but with the git backend supplied, mirroring
    /// [`GitManager::with_runner`].
    ///
    /// Exists so tests can drive a whole `WorkspaceManager` against an in-memory
    /// runner. Without it the `GitRunner` seam was reachable only one layer down,
    /// at `GitManager`, while every caller here constructs `WorkspaceManager`.
    ///
    /// Anything relying on a substitute runner should also be covered by the
    /// `GitRunner` contract tests, which assert that the real and in-memory
    /// runners agree; a fake that quietly disagrees makes tests pass while
    /// production breaks.
    pub fn with_runner<P: AsRef<Path>>(repo_path: P, runner: impl GitRunner + 'static) -> Self {
        let repo_path = repo_path.as_ref().to_path_buf();
        Self {
            repo_path: repo_path.clone(),
            git: GitManager::with_runner(repo_path, runner),
        }
    }

    pub fn add_worktree<P: AsRef<Path>>(&self, branch: &str, path: P) -> Result<()> {
        self.with_git_lock(|| self.git.add_worktree(branch, path.as_ref()))
    }

    pub fn workspace_path(&self, task_id: &str) -> PathBuf {
        self.repo_path
            .join("forge/_runtime/workspaces")
            .join(task_id)
    }

    pub fn provision_workspace(&self, task_id: &str) -> Result<PathBuf> {
        let workspace_path = self.workspace_path(task_id);

        if workspace_path.exists() {
            // If it exists, we assume it's already a worktree and just return it.
            return Ok(workspace_path);
        }

        // Branch name follows protocol Task ID
        let branch_name = format!("task/{task_id}");

        self.add_worktree(&branch_name, &workspace_path)?;

        Ok(workspace_path)
    }

    pub fn remove_worktree<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        self.with_git_lock(|| self.git.remove_worktree(path.as_ref()))
    }

    pub fn prune_worktree_safe<P: AsRef<Path>>(&self, path: P, main_branch: &str) -> Result<()> {
        let path = path.as_ref();
        let full_path = self.repo_path.join(path);

        let branch = self.git.get_worktree_branch(&full_path)?;
        if !self.git.is_branch_merged(&branch, main_branch)? {
            anyhow::bail!("Branch {branch} is not merged into {main_branch}");
        }

        if !Sanitizer::is_path_sanitary(&full_path)? {
            anyhow::bail!("Worktree {} has untracked files", path.display());
        }

        self.remove_worktree(path)
    }

    pub fn verify_review_readiness(&self) -> Result<()> {
        if !Sanitizer::is_path_sanitary(&self.repo_path)? {
            return Err(anyhow!(
                "Workspace is not sanitary. Please clean up or commit all changes."
            ));
        }
        Ok(())
    }

    pub fn commit_file<P: AsRef<Path>>(&self, file_path: P, message: &str) -> Result<()> {
        self.with_git_lock(|| self.git.commit_file(file_path.as_ref(), message))
    }

    /// Stages and commits several paths in one commit, under the git lock.
    pub fn commit_paths(&self, paths: &[&Path], message: &str) -> Result<bool> {
        self.with_git_lock(|| self.git.commit_paths(paths, message))
    }

    /// Force-deletes a local branch, under the git lock.
    pub fn delete_branch(&self, branch: &str) -> Result<()> {
        self.with_git_lock(|| self.git.delete_branch(branch))
    }

    pub fn commit_all(&self, message: &str) -> Result<()> {
        self.with_git_lock(|| self.git.commit_all(message))
    }

    pub fn commit_facility_update(&self, message: &str) -> Result<bool> {
        self.with_git_lock(|| self.git.commit_facility_update(message))
    }

    pub fn find_forge_root() -> PathBuf {
        PathDiscovery::find_forge_root()
    }

    pub fn find_forge_root_opt() -> Option<PathBuf> {
        PathDiscovery::find_forge_root_opt()
    }

    pub fn find_forge_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        PathDiscovery::find_forge_root_from(path)
    }

    pub fn find_git_root_from<P: AsRef<Path>>(path: P) -> Option<PathBuf> {
        PathDiscovery::find_git_root_from(path)
    }

    pub fn with_git_lock<F, R>(&self, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        let _guard = GIT_LOCK.lock().unwrap();
        f()
    }

    pub fn is_inside_work_tree(&self) -> bool {
        self.git.is_inside_work_tree()
    }

    pub fn is_sanitary(&self) -> Result<bool> {
        Sanitizer::is_path_sanitary(&self.repo_path)
    }

    pub fn sanitize(&self) -> Result<()> {
        Sanitizer::sanitize(&self.repo_path)
    }
}
