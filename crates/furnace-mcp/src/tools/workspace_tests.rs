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

mod when_sanitizing_workspace {
    use super::*;

    #[tokio::test]
    async fn should_successfully_remove_untracked_files_when_git_repo_exists() {
        let temp = tempdir().unwrap();
        setup_basic_repo(temp.path());
        std::fs::write(temp.path().join("untracked.txt"), "noise").unwrap();
        let res = call_tool("sanitize", &json!({}), temp.path(), None, None).await;
        assert!(!res["isError"].as_bool().unwrap());
        assert!(!temp.path().join("untracked.txt").exists());
    }

    #[tokio::test]
    async fn should_fail_when_git_repository_is_missing() {
        let temp = tempdir().unwrap();
        let res = call_tool("sanitize", &json!({}), temp.path(), None, None).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error sanitizing workspace")
        );
    }
}

mod when_adding_worktree {
    use super::*;

    #[tokio::test]
    async fn should_successfully_create_git_worktree() {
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
    async fn should_fail_when_repository_is_missing() {
        let temp = tempdir().unwrap();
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
}

mod when_removing_worktree {
    use super::*;

    #[tokio::test]
    async fn should_successfully_remove_git_worktree() {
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
    async fn should_fail_when_path_is_not_a_valid_worktree() {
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
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error removing worktree")
        );
    }

    #[tokio::test]
    async fn should_fail_when_repository_is_missing() {
        let temp = tempdir().unwrap();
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
}

mod when_pruning_worktree {
    use super::*;

    #[tokio::test]
    async fn should_fail_to_prune_when_worktree_path_does_not_exist() {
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
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error pruning worktree")
        );
    }
}

mod when_calling_unknown_workspace_tools {
    use super::*;

    #[tokio::test]
    async fn should_return_error_response() {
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
}
