use crate::tools::agent::call_tool;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_subagent_fail_invalid_spec() {
    let temp = tempdir().unwrap();
    let res = call_tool("subagent", &json!({"spec": "nonexistent", "taskId": "T1"}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(res["content"][0]["text"].as_str().unwrap().contains("Failed to resolve agent spec path"));
}

#[tokio::test]
async fn test_subagent_spawn_mock() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let agent_dir = project_root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST AGENT").unwrap();

    let bin_dir = project_root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\necho '{\"status\": \"SUCCESS\"}' > pulse_summary.json\nexit 0").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = call_tool("subagent", &json!({"spec": "test", "taskId": "T1"}), project_root).await;
    assert!(!res["isError"].as_bool().unwrap());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
