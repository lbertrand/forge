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

    /// Force-deletes a local branch. Callers that treat this as best-effort
    /// cleanup should ignore the error rather than reaching for `git` directly.
    pub fn delete_branch(&self, branch: &str) -> Result<()> {
        let output = self
            .runner
            .run_git_cmd(&self.repo_path, &["branch", "-D", branch])?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to delete branch {}: {}",
                branch,
                String::from_utf8_lossy(&output.stderr)
            ));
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
        self.runner.is_inside_work_tree(&self.repo_path)
    }

    /// Stages the given pathspecs and commits them.
    ///
    /// Returns `Ok(false)` when there was nothing staged to commit, so callers can
    /// distinguish "no change" from "committed" without inspecting git output.
    fn stage_and_commit(&self, subject: &str, pathspecs: &[&str], message: &str) -> Result<bool> {
        if !self.is_inside_work_tree() {
            return Err(anyhow!("Not a git repository"));
        }

        let mut add_args = Vec::with_capacity(pathspecs.len() + 1);
        add_args.push("add");
        add_args.extend_from_slice(pathspecs);

        let add_output = self.runner.run_git_cmd(&self.repo_path, &add_args)?;

        if !add_output.status.success() {
            return Err(anyhow!(
                "Failed to stage {}: {}",
                subject,
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        // `--exit-code` succeeds only when nothing is staged. This costs a
        // process, but it is the only locale-independent way to ask: git reports an
        // empty index on *stdout*, with wording that varies ("nothing to commit,
        // working tree clean" vs "nothing added to commit but untracked files
        // present"), so matching on the message is not a substitute.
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
            // git announces an empty index on stdout, not stderr, so check both.
            // The probe above normally catches this first; this remains as a
            // backstop for an index emptied between the two calls.
            let stdout = String::from_utf8_lossy(&commit_output.stdout);
            if stderr.contains("nothing to commit") || stdout.contains("nothing to commit") {
                return Ok(false);
            }
            return Err(anyhow!("Failed to commit {subject}: {stderr}"));
        }
        Ok(true)
    }

    pub fn commit_file(&self, file_path: &Path, message: &str) -> Result<()> {
        self.stage_and_commit("file", &[file_path.to_str().unwrap_or("")], message)
            .map(|_| ())
    }

    /// Stages several paths and commits them together.
    pub fn commit_paths(&self, paths: &[&Path], message: &str) -> Result<bool> {
        let pathspecs: Vec<&str> = paths.iter().map(|p| p.to_str().unwrap_or("")).collect();
        self.stage_and_commit("paths", &pathspecs, message)
    }

    pub fn commit_all(&self, message: &str) -> Result<()> {
        self.stage_and_commit("registry changes", &["forge/registry"], message)
            .map(|_| ())
    }

    pub fn commit_facility_update(&self, message: &str) -> Result<bool> {
        self.stage_and_commit(
            "facility changes",
            &["forge", ".agents", ".gitignore"],
            message,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::sanitization::MockGitRunner;

    mod when_driven_by_a_mock_runner {
        use super::*;

        #[test]
        fn should_stage_and_commit_through_the_runner() {
            let mock = MockGitRunner::new();
            let commits = mock.commit_messages.clone();
            let staged = mock.staged_files.clone();
            let manager = GitManager::with_runner(PathBuf::from("/virtual/repo"), mock);

            assert!(manager.is_inside_work_tree());

            let wt_path = PathBuf::from("/virtual/repo/worktree-1");
            manager.add_worktree("feature/test", &wt_path).unwrap();
            manager
                .commit_file(Path::new("test.txt"), "Add test file")
                .unwrap();
            manager.remove_worktree(&wt_path).unwrap();

            // The commit must actually reach the runner, not be skipped by a
            // misread `diff --cached --exit-code`.
            assert_eq!(commits.lock().unwrap().as_slice(), ["Add test file"]);
            // Committing clears the index.
            assert!(staged.lock().unwrap().is_empty());
        }

        #[test]
        fn should_commit_several_paths_in_one_commit() {
            let mock = MockGitRunner::new();
            let commits = mock.commit_messages.clone();
            let manager = GitManager::with_runner(PathBuf::from("/virtual/repo"), mock);

            let committed = manager
                .commit_paths(
                    &[
                        Path::new("forge/registry/manifest.json"),
                        Path::new("forge/registry/specifications/S0001/specification.md"),
                    ],
                    "merge(S0001-B001-T01): transition to COMPLETED",
                )
                .unwrap();

            assert!(committed);
            assert_eq!(
                commits.lock().unwrap().as_slice(),
                ["merge(S0001-B001-T01): transition to COMPLETED"]
            );
        }

        #[test]
        fn should_report_nothing_committed_when_index_is_empty() {
            let mock = MockGitRunner::new();
            let commits = mock.commit_messages.clone();
            let manager = GitManager::with_runner(PathBuf::from("/virtual/repo"), mock);

            let committed = manager.commit_paths(&[], "chore: no-op").unwrap();

            assert!(!committed);
            assert!(commits.lock().unwrap().is_empty());
        }

        #[test]
        fn should_delete_branch_through_the_runner() {
            let mock = MockGitRunner::new();
            let deleted = mock.deleted_branches.clone();
            let manager = GitManager::with_runner(PathBuf::from("/virtual/repo"), mock);

            manager.delete_branch("task/S0001-B001-T01").unwrap();

            assert_eq!(deleted.lock().unwrap().as_slice(), ["task/S0001-B001-T01"]);
        }

        #[test]
        fn should_reject_commits_outside_a_work_tree() {
            let mock = MockGitRunner::new().with_inside_work_tree(false);
            let manager = GitManager::with_runner(PathBuf::from("/virtual/repo"), mock);

            assert!(manager.commit_paths(&[Path::new("a.txt")], "msg").is_err());
        }
    }

    mod when_reporting_staged_state {
        use super::*;
        use crate::workspace::sanitization::GitRunner;

        // `git diff --cached --exit-code` exits 0 for "no differences" and 1 when
        // there is something staged. Getting this backwards silently turns every
        // commit into a no-op, so pin the semantics down.
        #[test]
        fn should_match_real_git_exit_code_semantics() {
            let mock = MockGitRunner::new();
            let repo = Path::new("/virtual/repo");
            let diff = ["diff", "--cached", "--exit-code"];

            let clean = mock.run_git_cmd(repo, &diff).unwrap();
            assert!(clean.status.success(), "no staged changes must exit 0");

            mock.run_git_cmd(repo, &["add", "a.txt"]).unwrap();

            let dirty = mock.run_git_cmd(repo, &diff).unwrap();
            assert!(!dirty.status.success(), "staged changes must exit non-zero");
        }
    }
}
