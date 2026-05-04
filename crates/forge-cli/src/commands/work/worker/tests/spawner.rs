use crate::commands::work::tests::setup_mock_gemini;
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

    setup_mock_gemini(path, 0);
    setup_agent_assets(path);

    let ws = path.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(
        path,
        SpawnConfig {
            project_root: path,
            workspace_path: temp.path(),
            task_id: "T01",
            global_id: "S0001-B001-T01",
            specification_id: "S0001",
            blueprint_id: "B001",
            persona_name: "smith",

            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
        },
        tokio::sync::watch::channel(false).1,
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
            project_root: root,
            workspace_path: temp.path(),
            task_id: "T01",
            global_id: "S0001-B001-T01",
            specification_id: "S0001",
            blueprint_id: "B001",
            persona_name: "smith",

            extra_instruction: None,
            timeout_minutes: None,
            task_path: None,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
        },
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_err());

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
        project_root: root,
        workspace_path: temp.path(),
        task_id: "T01",
        global_id: "S0001-B001-T01",
        specification_id: "S0001",
        blueprint_id: "B001",
        persona_name: "smith",

        extra_instruction: None,
        timeout_minutes: Some(0),
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
    };

    let res = spawn_agent(root, config, tokio::sync::watch::channel(false).1).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_config_write_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();

    // Ensure we don't launch real gemini if it somehow gets past setup
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/bin/false");
    }

    // Create a file where we expect the 'forge' directory to be
    fs::write(root.join("forge"), "NOT A DIR").unwrap();

    let config = SpawnConfig {
        project_root: root,
        workspace_path: root,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        specification_id: "S0001",
        blueprint_id: "B001",
        persona_name: "smith",

        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
    };

    let res = spawn_agent(root, config, tokio::sync::watch::channel(false).1).await;
    assert!(res.is_err());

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

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "6");
    }

    let config = SpawnConfig {
        project_root: root,
        workspace_path: temp.path(),
        task_id: "T01",
        global_id: "S0001-B001-T01",
        specification_id: "S0001",
        blueprint_id: "B001",
        persona_name: "smith",

        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
    };

    let heartbeat_log = root.join("heartbeat.log");
    let res = tokio::select! {
        res = spawn_agent(root, config, tokio::sync::watch::channel(false).1) => res,
        _ = async {
            tokio::time::sleep(Duration::from_secs(4)).await;
            fs::write(&heartbeat_log, "activity").unwrap();
            std::future::pending::<()>().await;
        } => unreachable!(),
    };

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_env_vars() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();
    setup_agent_assets(root);

    // Mock gemini to print env vars
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_env");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\necho \"SCOPE=$FORGE_TASK_SCOPE\"\necho \"GLOBAL=$FORGE_GLOBAL_ID\"\necho \"pulse COMPLETED\"\nexit 0").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let global_id = "S9999-B999-T99";
    let config = SpawnConfig {
        project_root: root,
        workspace_path: ws.as_path(),
        task_id: "T99",
        global_id,
        specification_id: "S9999",
        blueprint_id: "B999",
        persona_name: "smith",

        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
    };

    let res = spawn_agent(root, config, tokio::sync::watch::channel(false).1).await;
    assert!(res.is_ok());

    // Check logs for env vars
    let log_dir = root.join("forge/.runtime/tasks").join(global_id);
    let logs = fs::read_dir(&log_dir).unwrap();
    let mut found_scope = false;
    let mut found_global = false;

    for entry in logs {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_str()
            .unwrap()
            .starts_with("agent_smith_")
        {
            let content = fs::read_to_string(entry.path()).unwrap();
            if content.contains("SCOPE=S9999-B999-T99") {
                found_scope = true;
            }
            if content.contains("GLOBAL=S9999-B999-T99") {
                found_global = true;
            }
        }
    }

    assert!(found_scope, "FORGE_TASK_SCOPE not found in logs");
    assert!(found_global, "FORGE_GLOBAL_ID not found in logs");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_log_line_exhaustive() {
    let temp = tempdir().unwrap();
    let mut log_file = fs::File::create(temp.path().join("test.log")).unwrap();
    let mut suppressing_error = false;

    let cases = vec![
        ("Normal line", false, false),
        ("Retrying with backoff... GaxiosError: testing", true, true),
        ("  nested detail", true, false),    // Still suppressing
        ("New starting line", false, false), // Stops suppression
        ("Normal line after error", false, false),
        ("YOLO MODE active", false, false),           // Filtered
        ("Cached credentials found", false, false),   // Filtered
        ("Automatically approved", false, false),     // Filtered
        ("jsonrpc request", false, false),            // Filtered
        ("executing tool: write_file", false, false), // Filtered
        ("● Tool called", false, false),              // Filtered
        ("pulse FINISHED", false, false),             // Filtered
        ("pulse COMPLETED", false, false),            // Filtered
        ("pulse FAILED", false, false),               // Filtered
        ("SomeFunction()", false, false),             // Filtered
    ];

    for (line, expect_suppressing, _expect_output) in cases {
        crate::commands::work::worker::spawner::process_log_line(
            line,
            &mut log_file,
            "TEST",
            "S1-B1-T1",
            &mut suppressing_error,
        );
        assert_eq!(
            suppressing_error, expect_suppressing,
            "Failed on line: {}",
            line
        );
    }
}
