use super::*;
use crate::test_utils::SERIAL_TEST;
use std::fs;
use std::process::Command;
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
