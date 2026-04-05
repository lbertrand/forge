use crate::tools::agent::call_tool;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_subagent_fail_invalid_spec() {
    let temp = tempdir().unwrap();
    let res = call_tool(
        "subagent",
        &json!({"spec": "nonexistent", "global_id": "T1"}),
        temp.path(),
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Failed to resolve agent spec path")
    );
}

#[tokio::test]
async fn test_subagent_spawn_mock() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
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
        fs::write(
            &gemini_path,
            "#!/bin/sh\necho '{\"status\": \"SUCCESS\"}' > pulse_summary.json\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;
    if res["isError"].as_bool().unwrap() {
        println!("Error content: {:?}", res["content"]);
    }
    assert!(!res["isError"].as_bool().unwrap());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_subagent_spawn_fail_status() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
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
        fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;
    if !res["isError"].as_bool().unwrap() {
        println!("Expected error but got success: {:?}", res["content"]);
    }
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("error status")
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_subagent_handles_missing_summary() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let agent_dir = project_root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST").unwrap();
    let gemini_path = project_root.join("gemini");
    fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }
    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("without summary")
    );
    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_subagent_enforces_hard_timeout() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let agent_dir = project_root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST").unwrap();
    let gemini_path = project_root.join("gemini");
    fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }
    // Use very short timeout
    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1", "timeout_minutes": 0}),
        project_root,
    )
    .await;
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Hard Timeout")
    );
    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_subagent_hard_timeout() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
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
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SUBAGENT_TIMEOUT_SECONDS", "0");
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;
    if !res["isError"].as_bool().unwrap() {
        println!("Expected timeout error but got: {:?}", res["content"]);
    }
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Hard Timeout reached")
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SUBAGENT_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_subagent_silence_timeout() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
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
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SUBAGENT_SILENCE_TIMEOUT_SECONDS", "0");
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;
    if !res["isError"].as_bool().unwrap() {
        println!("Expected silence timeout but got: {:?}", res["content"]);
    }
    assert!(res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Silence Timeout")
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SUBAGENT_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_agent_unknown_tool() {
    let temp = tempdir().unwrap();
    let res = call_tool("unknown", &json!({}), temp.path()).await;
    assert!(res["isError"].as_bool().unwrap());
}

#[tokio::test]
async fn test_subagent_eof_stdout() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let agent_dir = project_root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST AGENT").unwrap();

    let bin_dir = project_root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    // Output invalid UTF-8 to stdout
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(
            &gemini_path,
            "#!/bin/sh\nprintf '\\xff\\xff\\xff\\n' ; while true; do sleep 1; done",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;

    if res["isError"].as_bool().unwrap()
        || !res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("EOF on stdout")
    {
        println!("Result: {:?}", res);
    }
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("EOF on stdout")
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_subagent_eof_stderr() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let agent_dir = project_root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST AGENT").unwrap();

    let bin_dir = project_root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    // Output invalid UTF-8 to stderr
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(
            &gemini_path,
            "#!/bin/sh\nprintf '\\xff\\xff\\xff\\n' >&2 ; while true; do sleep 1; done",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;

    if res["isError"].as_bool().unwrap()
        || !res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("EOF on stderr")
    {
        println!("Result: {:?}", res);
    }
    assert!(!res["isError"].as_bool().unwrap());
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("EOF on stderr")
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_subagent_heartbeat_and_activity() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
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
        // Mock that outputs periodically to trigger heartbeats and activity
        fs::write(
            &gemini_path,
            "#!/bin/sh\necho \"activity\"\nsleep 2\necho \"more activity\"\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SUBAGENT_HEARTBEAT_INTERVAL_SECONDS", "1");
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;
    assert!(!res["isError"].as_bool().unwrap());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SUBAGENT_HEARTBEAT_INTERVAL_SECONDS");
    }
}

#[tokio::test]
async fn test_subagent_stderr_logging() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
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
        fs::write(
            &gemini_path,
            "#!/bin/sh\necho \"error message\" >&2\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = call_tool(
        "subagent",
        &json!({"spec": "test", "global_id": "T1"}),
        project_root,
    )
    .await;

    assert!(!res["isError"].as_bool().unwrap());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
