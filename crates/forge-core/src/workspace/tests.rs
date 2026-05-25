use super::*;
use crate::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn setup_basic_repo(path: &Path) {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .unwrap();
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

    let file_path = path.join("initial.txt");
    fs::write(&file_path, "initial").unwrap();

    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "initial"])
        .output()
        .unwrap();
}

#[tokio::test]
async fn test_git_manager_commit_file() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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

    // 3. Staging failure
    let manager3 = GitManager::new(repo_dir.clone());
    assert!(
        manager3
            .commit_file(&repo_dir.join("NON_EXISTENT"), "msg")
            .is_err()
    );

    // 4. get_worktree_branch failure
    let wt_missing = temp.path().join("missing_wt");
    assert!(manager3.get_worktree_branch(&wt_missing).is_err());
}

#[tokio::test]
async fn test_is_branch_merged() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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

#[tokio::test]
async fn test_git_manager_commit_all_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let non_git = temp.path().to_path_buf();
    let manager = GitManager::new(non_git.clone());
    // Not a git repo
    assert!(manager.commit_all("test").is_err());
}

#[tokio::test]
async fn test_is_branch_merged_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let non_git = temp.path().to_path_buf();
    let manager = GitManager::new(non_git.clone());
    // Not a git repo
    assert!(manager.is_branch_merged("main", "HEAD").is_err());
}

#[test]
fn test_is_inside_work_tree() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let manager = GitManager::new(path.to_path_buf());
    assert!(!manager.is_inside_work_tree());
}

#[tokio::test]
async fn test_sanitizer_errors() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let non_git = temp.path().to_path_buf();
    fs::create_dir_all(&non_git).unwrap();

    // 1. is_path_sanitary fail (not a git repo)
    assert!(Sanitizer::is_path_sanitary(&non_git).is_err());

    // 2. sanitize fail (not a git repo)
    assert!(Sanitizer::sanitize(&non_git).is_err());
}

#[tokio::test]
async fn test_path_discovery() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    // PathDiscovery uses static methods
    let git_root = PathDiscovery::find_git_root_from(&repo_dir).unwrap();
    assert_eq!(
        git_root.canonicalize().unwrap(),
        repo_dir.canonicalize().unwrap()
    );
}

#[tokio::test]
async fn test_find_forge_root_sub_dir() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    // Initialize git repo to satisfy stricter root discovery (RE-11)
    std::process::Command::new("git")
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();

    fs::create_dir_all(root.join("forge")).unwrap();
    let sub = root.join("a/b/c");
    fs::create_dir_all(&sub).unwrap();

    let old_cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&sub).unwrap();

    let found = PathDiscovery::find_forge_root();
    assert!(found.join("forge").is_dir());

    std::env::set_current_dir(old_cwd).unwrap();
}

#[test]
fn test_find_git_root_manual_fallback() {
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    // Initialize real git repo instead of dummy .git dir
    std::process::Command::new("git")
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();

    let sub = root.join("a/b/c");
    fs::create_dir_all(&sub).unwrap();

    let found = PathDiscovery::find_git_root_from(&sub).unwrap();
    assert!(found.join(".git").exists());
}

#[tokio::test]
async fn test_workspace_manager_errors() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let non_git = temp.path().to_path_buf();
    let manager = WorkspaceManager::new(non_git.clone());

    assert!(manager.is_sanitary().is_err());
}

#[tokio::test]
async fn test_workspace_manager_prune_safe_errors() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let non_git = temp.path().to_path_buf();
    let manager = WorkspaceManager::new(non_git.clone());

    assert!(manager.prune_worktree_safe("B1", "T1").is_err());
}

#[tokio::test]
async fn test_add_worktree() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = WorkspaceManager::new(repo_dir.clone());
    let wt_path = temp.path().join("wt1");

    manager.add_worktree("B1-T1", &wt_path).unwrap();
    assert!(wt_path.exists());
    assert!(wt_path.join("initial.txt").exists());
}

#[tokio::test]
async fn test_remove_worktree() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = WorkspaceManager::new(repo_dir.clone());
    let wt_path = temp.path().join("wt1");

    manager.add_worktree("B1-T1", &wt_path).unwrap();
    manager.remove_worktree(&wt_path).unwrap();
    assert!(!wt_path.exists());
}

#[tokio::test]
async fn test_git_manager_commit_all_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = GitManager::new(repo_dir.clone());

    // Create registry dir and a file
    let registry_dir = repo_dir.join("forge/registry");
    fs::create_dir_all(&registry_dir).unwrap();
    fs::write(registry_dir.join("test.json"), "{}").unwrap();

    // 1. Success commit all
    manager.commit_all("chore: test commit all").unwrap();

    // 2. No changes commit all
    manager.commit_all("chore: test again").unwrap();
}

#[tokio::test]
async fn test_git_manager_is_inside_work_tree_real() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = GitManager::new(repo_dir);
    assert!(manager.is_inside_work_tree());
}

#[tokio::test]
async fn test_git_manager_errors_extra() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = GitManager::new(repo_dir.clone());

    // 1. Add worktree failure (invalid path)
    assert!(
        manager
            .add_worktree("B1-T1", Path::new("/invalid/path"))
            .is_err()
    );

    // 2. Remove worktree failure (invalid path)
    assert!(manager.remove_worktree(Path::new("/invalid/path")).is_err());

    // 3. commit_file fail (not git repo)
    let non_git = temp.path().join("non_git");
    fs::create_dir_all(&non_git).unwrap();
    let manager_fail = GitManager::new(non_git.clone());
    assert!(
        manager_fail
            .commit_file(Path::new("test.txt"), "msg")
            .is_err()
    );

    // 4. Staging failure in commit_all
    let registry_dir = repo_dir.join("forge/registry");
    fs::create_dir_all(&registry_dir).unwrap();
    // commit_all will fail if we pass a non-existent file path inside add
    // but here it's hardcoded to forge/registry.
    // Let's try to commit a non-existent file in commit_file
    assert!(
        manager
            .commit_file(&repo_dir.join("MISSING"), "msg")
            .is_err()
    );
}

#[test]
fn test_git_manager_commit_file_add_fail() {
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    let _repo = git2::Repository::init(&repo_dir).unwrap();

    let manager = GitManager::new(repo_dir.clone());
    // Try to commit a non-existent file
    let res = manager.commit_file(&repo_dir.join("MISSING"), "msg");
    assert!(res.is_err());
}

#[test]
fn test_git_manager_commit_all_add_fail() {
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    let _repo = git2::Repository::init(&repo_dir).unwrap();

    let manager = GitManager::new(repo_dir.clone());
    // Forge registry doesn't exist, so git add forge/registry should fail
    let res = manager.commit_all("msg");
    assert!(res.is_err());
}

#[test]
fn test_find_git_root_none() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Should return None if no .git found in parents
    let found = PathDiscovery::find_git_root_from(root);
    assert!(found.is_none());
}

#[tokio::test]
async fn test_git_manager_commit_all_no_changes_mock() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    // Create registry dir but no files to ensure git add has nothing new
    let reg_dir = repo_dir.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manager = GitManager::new(repo_dir);
    let res = manager.commit_all("nothing");
    assert!(res.is_ok()); // GitManager handles "nothing to commit"
}

#[tokio::test]
async fn test_provision_workspace_existing() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = WorkspaceManager::new(&repo_dir);
    let ws_path = repo_dir.join("forge/.runtime/workspaces/T1");
    fs::create_dir_all(&ws_path).unwrap();

    let res = manager.provision_workspace("T1").unwrap();
    assert_eq!(res.canonicalize().unwrap(), ws_path.canonicalize().unwrap());
}

#[tokio::test]
async fn test_verify_review_readiness_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = WorkspaceManager::new(&repo_dir);
    fs::write(repo_dir.join("dirty.txt"), "dirty").unwrap();

    assert!(manager.verify_review_readiness().is_err());
}

#[tokio::test]
async fn test_workspace_helpers() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = WorkspaceManager::new(&repo_dir);
    assert!(manager.is_inside_work_tree());

    // Ensure it's sanitary
    let is_sanitary = manager.is_sanitary().unwrap();
    if !is_sanitary {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["status"])
            .output()
            .unwrap();
        println!("Git status: {}", String::from_utf8_lossy(&output.stdout));
    }
    assert!(is_sanitary);
    assert!(manager.sanitize().is_ok());
}

#[tokio::test]
async fn test_prune_worktree_safe_failures() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    setup_basic_repo(&repo_dir);

    let manager = WorkspaceManager::new(&repo_dir);
    let wt_path = temp.path().join("wt1");

    // 1. Create worktree on a new branch WITH A NEW COMMIT NOT merged into main
    manager.add_worktree("feature-branch", &wt_path).unwrap();

    fs::write(wt_path.join("feature.txt"), "feature").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&wt_path)
        .args(["add", "feature.txt"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&wt_path)
        .args(["commit", "-m", "feature commit"])
        .output()
        .unwrap();

    // Should fail because feature-branch is not merged into main
    let res = manager.prune_worktree_safe(&wt_path, "main");
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("is not merged"));

    // 2. Test unsanitary fail (even if merged)
    fs::write(wt_path.join("untracked.txt"), "new").unwrap();
    let res2 = manager.prune_worktree_safe(&wt_path, "feature-branch");
    assert!(res2.is_err());
    assert!(
        res2.unwrap_err()
            .to_string()
            .contains("has untracked files")
    );
}
