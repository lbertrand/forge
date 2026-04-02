use crate::commands::work::orchestrator::tests::setup_mock_gemini;
use crate::commands::work::worker::tests::setup_agent_assets;
use crate::commands::work::worker::{SpawnConfig, spawn_agent};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::time::Duration;
use tempfile::tempdir;

#[tokio::test]
async fn test_spawn_agent_mock() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();

    setup_mock_gemini(path);
    setup_agent_assets(path);

    let ws = path.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(
        path,
        SpawnConfig {
            workspace_path: &ws,
            task_id: "T1",
            persona_name: "smith",
            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
        },
    )
    .await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_binary_not_found() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/path");
    }

    let res = spawn_agent(
        root,
        SpawnConfig {
            workspace_path: &ws,
            task_id: "T1",
            persona_name: "test",
            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
        },
    )
    .await;
    assert!(res.is_err());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_agent_assets(root);

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_timeout");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@timeout /t 10").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "1");
    }

    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(
        root,
        SpawnConfig {
            workspace_path: &ws,
            task_id: "T1",
            persona_name: "smith",
            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
        },
    )
    .await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_silence_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_agent_assets(root);

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_silence");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@timeout /t 10").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
    }

    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(
        root,
        SpawnConfig {
            workspace_path: &ws,
            task_id: "T1",
            persona_name: "smith",
            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
        },
    )
    .await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("silence timeout"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_timeout_env() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_agent_assets(&path);
    setup_mock_gemini(&path);

    unsafe {
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "10");
    }

    let ws = path.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(
        &path,
        SpawnConfig {
            workspace_path: &ws,
            task_id: "T1",
            persona_name: "smith",
            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
        },
    )
    .await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_exit_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let agent_dir = root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST").unwrap();

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_fail");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@exit 1").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = spawn_agent(
        root,
        SpawnConfig {
            workspace_path: &ws,
            task_id: "T1",
            persona_name: "test",
            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
        },
    )
    .await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("exited with status"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_log_line_filters() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut log_file = fs::File::create(&log_path).unwrap();
    let mut suppressing_error = false;

    use crate::commands::work::worker::spawner::process_log_line;
    process_log_line(
        "normal line",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "executing tool",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "YOLO mode",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "cached credentials",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "automatically approved",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "jsonrpc",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "● tool",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "pulse FINISHED",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "pulse COMPLETED",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "pulse FAILED",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line(
        "something()",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    process_log_line("", &mut log_file, "AGENT", "T1", &mut suppressing_error);

    log_file.sync_all().unwrap(); // Flush to disk

    let content = fs::read_to_string(log_path).unwrap();
    // The log file SHOULD contain everything. Filtering is for stdout.
    assert!(content.contains("normal line"));
    assert!(content.contains("executing tool"));
}

#[test]
fn test_process_log_line_error_suppression() {
    use crate::commands::work::worker::spawner::process_log_line;
    let temp = tempfile::tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut log_file = fs::File::create(&log_path).unwrap();
    let mut suppressing_error = false;

    // 1. Trigger suppression
    process_log_line(
        "Retrying with backoff... GaxiosError: Service Unavailable",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    assert!(suppressing_error);

    // 2. Dump lines should be suppressed (not printed to stdout, but written to log)
    // We can't easily check stdout here without more mocking, but we can check suppressing_error state
    process_log_line(
        " { \"error\": \"dump\" }",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    assert!(suppressing_error);
    process_log_line(
        "response: { ... }",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    assert!(suppressing_error);

    // 3. Normal line should clear suppression
    process_log_line(
        "Normal activity",
        &mut log_file,
        "AGENT",
        "T1",
        &mut suppressing_error,
    );
    assert!(!suppressing_error);
}

#[tokio::test]
async fn test_spawn_agent_config_write_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();

    // Create .runtime as a file to trigger error in mkdir
    fs::write(root.join("ws"), "NOT A DIR").unwrap();

    let config = SpawnConfig {
        workspace_path: &root.join("ws"),
        task_id: "T1",
        persona_name: "smith",
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
    };

    let res = spawn_agent(root, config).await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_spawn_agent_wait_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();
    setup_agent_assets(root);

    // Mock gemini to fail immediately
    let bin_dir = root.join("bin");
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

    let config = SpawnConfig {
        workspace_path: &ws,
        task_id: "T1",
        persona_name: "smith",
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
    };

    let res = spawn_agent(root, config).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("exited with status"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_hard_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();
    setup_agent_assets(root);

    // Mock gemini to sleep
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_hard");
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
    }

    let config = SpawnConfig {
        workspace_path: &ws,
        task_id: "T1",
        persona_name: "smith",
        extra_instruction: None,
        timeout_minutes: Some(0),
        task_path: None,
        blueprint_path: None,
    };

    let res = spawn_agent(root, config).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_log_heartbeat() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();
    setup_agent_assets(root);

    // Mock gemini to sleep for 8 seconds
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_heartbeat");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\nsleep 8\nexit 0").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@timeout /t 8\n@exit 0").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        // Set silence timeout to 6 seconds (more than 5s check but less than 8s sleep)
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "6");
    }

    let config = SpawnConfig {
        workspace_path: &ws,
        task_id: "T1",
        persona_name: "smith",
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
    };

    // Run agent and heartbeat update in parallel using select!
    let heartbeat_log = ws.join("heartbeat.log");
    let res = tokio::select! {
        res = spawn_agent(temp.path(), config) => res,
        _ = async {
            // Wait 4 seconds, then update a log file in the workspace
            tokio::time::sleep(Duration::from_secs(4)).await;
            fs::write(&heartbeat_log, "activity").unwrap();
            // Keep the future alive so it doesn't return before the agent
            std::future::pending::<()>().await;
        } => unreachable!(),
    };

    // If heartbeat worked, it should succeed after 8 seconds total.
    // Without heartbeat, it would have timed out at 6 seconds of silence.
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}
