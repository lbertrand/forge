//! Behaviour every [`GitRunner`] must share.
//!
//! The point of this file is that a substitute runner is only useful if it agrees
//! with real git. `MockGitRunner` once had `diff --cached --exit-code` inverted,
//! which silently turned every commit through it into a no-op while the tests
//! using it still passed. These assertions run twice, once against the real
//! runner and once against the in-memory one, so that class of drift fails loudly.
//!
//! Assert only what both can honour. Anything that needs real git's full
//! behaviour belongs in the integration tests, not here.

use crate::workspace::sanitization::{GitRunner, MockGitRunner, RealGitRunner};
use std::path::Path;
use std::process::Command;

/// `git diff --cached --exit-code` follows diff(1): 0 means "no staged
/// difference", non-zero means "there is something to commit". Getting this
/// backwards makes every caller skip the commit it was about to make.
fn assert_exit_code_polarity<G: GitRunner>(git: &G, repo: &Path, label: &str) {
    let diff = ["diff", "--cached", "--exit-code"];

    let clean = git.run_git_cmd(repo, &diff).unwrap();
    assert!(clean.status.success(), "{label}: a clean index must exit 0");

    git.run_git_cmd(repo, &["add", "contract.txt"]).unwrap();

    let staged = git.run_git_cmd(repo, &diff).unwrap();
    assert!(
        !staged.status.success(),
        "{label}: a staged change must exit non-zero"
    );
}

/// Committing empties the index, so the next `diff --cached` reports clean again.
fn assert_commit_clears_the_index<G: GitRunner>(git: &G, repo: &Path, label: &str) {
    let diff = ["diff", "--cached", "--exit-code"];

    git.run_git_cmd(repo, &["add", "contract.txt"]).unwrap();
    let before = git.run_git_cmd(repo, &diff).unwrap();
    assert!(
        !before.status.success(),
        "{label}: expected a staged change"
    );

    let commit = git
        .run_git_cmd(repo, &["commit", "-m", "contract"])
        .unwrap();
    assert!(commit.status.success(), "{label}: the commit must succeed");

    let after = git.run_git_cmd(repo, &diff).unwrap();
    assert!(
        after.status.success(),
        "{label}: the index must be clean after committing"
    );
}

/// A repository reports itself as a work tree, and `status --porcelain` succeeds
/// there. This is the probe `GitManager` uses to reject non-repositories.
fn assert_reports_a_work_tree<G: GitRunner>(git: &G, repo: &Path, label: &str) {
    assert!(
        git.is_inside_work_tree(repo),
        "{label}: a repository must report as a work tree"
    );

    let status = git
        .run_git_cmd(repo, &["status", "--porcelain", "--", "."])
        .unwrap();
    assert!(status.status.success(), "{label}: status must succeed");
}

/// `worktree add` must create a worktree, not be mistaken for staging a file.
/// The in-memory runner matched "add" anywhere in the arguments and so recorded a
/// worktree creation as a staged path.
fn assert_worktree_add_is_not_staging<G: GitRunner>(
    git: &G,
    repo: &Path,
    into: &Path,
    label: &str,
) {
    let out = git
        .run_git_cmd(
            repo,
            &[
                "worktree",
                "add",
                "-b",
                "task/contract",
                into.to_str().unwrap(),
            ],
        )
        .unwrap();
    assert!(out.status.success(), "{label}: worktree add must succeed");

    let staged = git
        .run_git_cmd(repo, &["diff", "--cached", "--exit-code"])
        .unwrap();
    assert!(
        staged.status.success(),
        "{label}: adding a worktree must not stage anything"
    );
}

mod when_driving_the_real_runner {
    use super::*;
    use tempfile::tempdir;

    fn repo() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        let path = dir.path();
        for args in [
            vec!["init"],
            vec!["config", "user.email", "t@e.com"],
            vec!["config", "user.name", "t"],
            vec!["commit", "--allow-empty", "-m", "base"],
        ] {
            let out = Command::new("git")
                .arg("-C")
                .arg(path)
                .args(&args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?} failed");
        }
        std::fs::write(path.join("contract.txt"), "content").unwrap();
        dir
    }

    #[test]
    fn should_follow_exit_code_polarity() {
        let dir = repo();
        assert_exit_code_polarity(&RealGitRunner, dir.path(), "real");
    }

    #[test]
    fn should_clear_the_index_on_commit() {
        let dir = repo();
        assert_commit_clears_the_index(&RealGitRunner, dir.path(), "real");
    }

    #[test]
    fn should_report_a_work_tree() {
        let dir = repo();
        assert_reports_a_work_tree(&RealGitRunner, dir.path(), "real");
    }

    #[test]
    fn should_not_treat_worktree_add_as_staging() {
        let dir = repo();
        let into = dir.path().join("linked-wt");
        assert_worktree_add_is_not_staging(&RealGitRunner, dir.path(), &into, "real");
    }

    #[test]
    fn should_not_report_a_plain_directory_as_a_work_tree() {
        let dir = tempdir().unwrap();
        assert!(!RealGitRunner.is_inside_work_tree(dir.path()));
    }
}

mod when_driving_the_in_memory_runner {
    use super::*;

    // The in-memory runner never touches disk, so the path need not exist.
    const VIRTUAL: &str = "/virtual/contract-repo";

    #[test]
    fn should_follow_exit_code_polarity() {
        assert_exit_code_polarity(&MockGitRunner::new(), Path::new(VIRTUAL), "in-memory");
    }

    #[test]
    fn should_clear_the_index_on_commit() {
        assert_commit_clears_the_index(&MockGitRunner::new(), Path::new(VIRTUAL), "in-memory");
    }

    #[test]
    fn should_report_a_work_tree() {
        assert_reports_a_work_tree(&MockGitRunner::new(), Path::new(VIRTUAL), "in-memory");
    }

    #[test]
    fn should_not_treat_worktree_add_as_staging() {
        assert_worktree_add_is_not_staging(
            &MockGitRunner::new(),
            Path::new(VIRTUAL),
            Path::new("/virtual/linked-wt"),
            "in-memory",
        );
    }

    #[test]
    fn should_not_report_a_work_tree_when_told_it_is_not_one() {
        let mock = MockGitRunner::new().with_inside_work_tree(false);
        assert!(!mock.is_inside_work_tree(Path::new(VIRTUAL)));
    }
}
