use crate::tools::workspace::call_tool;
use serde_json::json;
use std::process::Command;
use tempfile::tempdir;

fn setup_basic_repo(path: &std::path::Path) {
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

#[tokio::test]
async fn test_workspace_sanitize() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    std::fs::write(temp.path().join("untracked.txt"), "noise").unwrap();
    let res = call_tool("sanitize", &json!({}), temp.path(), None, None).await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(!temp.path().join("untracked.txt").exists());
}

#[tokio::test]
async fn test_add_worktree_error() {
    let temp = tempdir().unwrap();
    // No git repo, so add_worktree will fail
    let res = call_tool(
        "add_worktree",
        &json!({"branch": "b", "path": "p"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error adding worktree")
    );
}

#[tokio::test]
async fn test_remove_worktree_error() {
    let temp = tempdir().unwrap();
    // No git repo, so remove_worktree will fail
    let res = call_tool(
        "remove_worktree",
        &json!({"path": "p"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error removing worktree")
    );
}

#[tokio::test]
async fn test_add_worktree() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    let wt_path = temp.path().join("wt");

    let res = call_tool(
        "add_worktree",
        &json!({"branch": "feat", "path": "wt"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(wt_path.exists());
}

#[tokio::test]
async fn test_remove_worktree_routing() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    let res = call_tool(
        "remove_worktree",
        &json!({"path": "nonexistent"}),
        temp.path(),
        None,
        None,
    )
    .await;
    // Error expected because path is not a worktree
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error removing worktree")
    );
}

#[tokio::test]
async fn test_prune_worktree_routing() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    let res = call_tool(
        "prune_worktree",
        &json!({"path": "nonexistent", "mainBranch": "master"}),
        temp.path(),
        None,
        None,
    )
    .await;
    // Error expected
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error pruning worktree")
    );
}

#[tokio::test]
async fn test_workspace_unknown_tool() {
    let temp = tempdir().unwrap();
    let res = call_tool("unknown_tool", &json!({}), temp.path(), None, None).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Unknown workspace tool")
    );
}

#[tokio::test]
async fn test_remove_worktree_success() {
    let temp = tempdir().unwrap();
    setup_basic_repo(temp.path());
    let wt_path = temp.path().join("wt");

    // First add it
    Command::new("git")
        .arg("-C")
        .arg(temp.path())
        .args(["worktree", "add", "-b", "feat-wt", "wt"])
        .output()
        .unwrap();

    assert!(wt_path.exists());

    let res = call_tool(
        "remove_worktree",
        &json!({"path": "wt"}),
        temp.path(),
        None,
        None,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Worktree at path wt removed")
    );
    assert!(!wt_path.exists());
}

#[tokio::test]
async fn test_workspace_sanitize_fail() {
    let temp = tempdir().unwrap();
    // No git repo, sanitize will fail
    let res = call_tool("sanitize", &json!({}), temp.path(), None, None).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Error sanitizing workspace")
    );
}

