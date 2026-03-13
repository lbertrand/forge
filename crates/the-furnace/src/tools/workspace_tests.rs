use crate::tools::workspace::call_tool;
use serde_json::json;
use std::process::Command;
use tempfile::tempdir;

fn setup_basic_repo(path: &std::path::Path) {
    Command::new("git").arg("init").arg(path).output().unwrap();
    Command::new("git").arg("-C").arg(path).args(["config", "user.email", "t@e.com"]).output().unwrap();
    Command::new("git").arg("-C").arg(path).args(["config", "user.name", "t"]).output().unwrap();
    Command::new("git").arg("-C").arg(path).args(["commit", "--allow-empty", "-m", "i"]).output().unwrap();
}

#[tokio::test]
async fn test_workspace_sanitize() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    std::fs::write(temp.path().join("untracked.txt"), "noise").unwrap();

    let res = call_tool("sanitize", &json!({}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(!temp.path().join("untracked.txt").exists());
}

#[tokio::test]
async fn test_add_worktree() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    let wt_path = temp.path().join("wt");

    let res = call_tool("add_worktree", &json!({"branch": "feat", "path": "wt"}), temp.path()).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(wt_path.exists());
}
