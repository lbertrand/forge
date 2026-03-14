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

#[test]
fn test_git_manager_errors() {
    let _guard = SERIAL_TEST.lock().unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    // No repo setup here yet
    
    let manager = GitManager::new(repo_dir.clone());
    
    // 1. rev-parse fail (no git dir)
    assert!(manager.get_worktree_branch(temp.path()).is_err());

    // 2. add_worktree fail (no repo)
    assert!(manager.add_worktree("b", &temp.path().join("wt")).is_err());

    // 3. remove_worktree fail (no repo)
    assert!(manager.remove_worktree(&temp.path().join("wt")).is_err());
}

#[test]
fn test_git_manager_commit_file() {
    let _guard = SERIAL_TEST.lock().unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = GitManager::new(repo_dir.clone());
    let file_path = repo_dir.join("test.txt");
    fs::write(&file_path, "content").unwrap();

    // 1. Success commit
    manager.commit_file(&file_path, "feat: test").unwrap();

    // 2. No changes commit (nothing to commit)
    manager.commit_file(&file_path, "feat: test again").unwrap();

    // 3. Commit in non-git dir (should be Ok() per current implementation)
    let non_git = temp.path().join("non-git");
    fs::create_dir_all(&non_git).unwrap();
    let manager2 = GitManager::new(non_git.clone());
    manager2.commit_file(&non_git.join("file.txt"), "msg").unwrap();
}

#[test]
fn test_is_branch_merged() {
    let _guard = SERIAL_TEST.lock().unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = GitManager::new(repo_dir.clone());
    
    // Current HEAD is ancestor of HEAD
    assert!(manager.is_branch_merged("HEAD", "HEAD").unwrap());
    
    // Non-existent branch
    assert!(!manager.is_branch_merged("non-existent", "HEAD").unwrap());
}

#[test]
fn test_sanitizer_errors() {
    let _guard = SERIAL_TEST.lock().unwrap();
    let temp = tempdir().unwrap();
    let non_git = temp.path().join("non-git");
    fs::create_dir_all(&non_git).unwrap();
    
    // 1. is_path_sanitary fail (not a git repo)
    assert!(Sanitizer::is_path_sanitary(&non_git).is_err());

    // 2. sanitize fail (not a git repo)
    assert!(Sanitizer::sanitize(&non_git).is_err());
}

#[test]
fn test_path_discovery() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let sub = root.join("a/b/c");
    fs::create_dir_all(&sub).unwrap();

    // 1. find_git_root_from with .git dir
    fs::create_dir(root.join(".git")).unwrap();
    assert_eq!(PathDiscovery::find_git_root_from(&sub).unwrap(), root);

    // 2. find_forge_root with forge dir
    fs::create_dir(root.join("forge")).unwrap();
    // We can't easily test find_forge_root() perfectly because it uses env::current_dir(),
    // but we covered find_git_root_from which is the core logic.
    assert!(PathDiscovery::find_git_root_from(root).is_some());
}

#[test]
fn test_workspace_manager_errors() {
    let _guard = SERIAL_TEST.lock().unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    
    let manager = WorkspaceManager::new(root);
    
    // 1. is_sanitary fail (not git repo)
    assert!(manager.is_sanitary().is_err());

    // 2. sanitize fail (not git repo)
    assert!(manager.sanitize().is_err());
}
