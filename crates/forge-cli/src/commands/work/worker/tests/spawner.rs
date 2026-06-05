use crate::commands::work::worker::executor::{MockExecutor, SpawnConfig};
use crate::commands::work::worker::spawner::{process_log_line, spawn_agent};
use once_cell::sync::Lazy;
use std::fs;
use std::path::Path;
use tempfile::tempdir;
use tokio::sync::Mutex;
use tokio::sync::watch;

static SERIAL_TEST: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

fn create_test_config<'a>(path: &'a Path, global_id: &'a str) -> SpawnConfig<'a> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: Some("T01"),
        global_id: Some(global_id),
        specification_id: Some("S0001"),
        blueprint_id: Some("B001"),
        persona_name: "smith",
        is_interactive: false,
        extra_instruction: None,
        timeout_minutes: Some(1),
    }
}

#[tokio::test]
async fn test_spawn_agent_success() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_ok());

    // Verify log file creation
    let runtime_dir = path.join("forge/_runtime/tasks").join(global_id);
    let logs: Vec<_> = fs::read_dir(runtime_dir)
        .unwrap()
        .map(|r| r.unwrap().path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("log"))
        .collect();
    assert!(!logs.is_empty());

    let log_content = fs::read_to_string(&logs[0]).unwrap();
    assert!(log_content.contains("--- AGENT PROMPT ---"));
    assert!(log_content.contains("pulse COMPLETED"));
}

#[tokio::test]
async fn test_spawn_agent_failure() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T02";
    let config = create_test_config(path, global_id);

    let executor = MockExecutor::new(false).with_stderr("Error occurred\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("SMITH subagent exited with status"));
    assert!(err.contains("Error occurred"));
}

#[tokio::test]
async fn test_spawn_agent_timeout() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T03";
    let mut config = create_test_config(path, global_id);
    config.timeout_minutes = Some(0); // Forces immediate timeout if check is fast
    unsafe {
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "1");
    }

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_secs(10));
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("timed out"));
}

#[tokio::test]
async fn test_spawn_agent_silence_timeout() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T04";
    let config = create_test_config(path, global_id);
    unsafe {
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
    }

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_secs(5));
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("silence timeout"));
}

#[tokio::test]
async fn test_spawn_agent_shutdown() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = Box::leak(Box::new(tempdir().unwrap()));
    let path = temp.path();
    let global_id = "S0001-B001-T05";
    let config = create_test_config(path, global_id);

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_secs(10));
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let task = tokio::spawn(async move { spawn_agent(&executor, config, shutdown_rx).await });

    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    shutdown_tx.send(true).unwrap();

    let result = task.await.unwrap();
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Shutdown requested")
    );
}

#[tokio::test]
async fn test_process_log_line_exhaustive() {
    let temp = tempdir().unwrap();
    let mut log_file = Some(fs::File::create(temp.path().join("test.log")).unwrap());
    let mut suppressing_error = false;
    let mut critical_error = None;
    let mut last_line = None;

    let cases = vec![
        ("", false, false),
        ("   ", false, false),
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
        (
            "I0524 06:09:32.858821  7250 server.go:1301] Info log",
            false,
            false,
        ), // Filtered (glog)
        (
            "W0524 06:09:33.189794  7250 launchmanager.go:69] Warning log",
            false,
            false,
        ), // Filtered (glog)
        (
            "I0524 06:09:33.197069  7250 log.go:398] Error log",
            false,
            false,
        ), // Filtered (glog)
    ];

    for (line, expect_suppressing, _expect_output) in cases {
        process_log_line(
            line,
            &mut log_file,
            "TEST",
            "S1-B1-T1",
            &mut suppressing_error,
            &mut critical_error,
            &mut last_line,
        );
        assert_eq!(
            suppressing_error, expect_suppressing,
            "Failed on line: {}",
            line
        );
    }

    let mut suppressing_error = false;
    let mut critical_error = None;
    let mut last_line = None;

    let cases = vec![
        ("Normal log line", false, false),
        (
            "TerminalQuotaError: You have exhausted your capacity on this model. Your quota will reset after 21h.",
            true,
            true,
        ),
        ("  at classifyGoogleError (file:///...)", true, false), // Suppressed stack trace
        ("QUOTA_EXHAUSTED: quota exceeded", true, true),
        ("  more details", true, false), // Still suppressed
        ("Normal line again", false, false),
    ];

    for (line, expect_suppressing, _expect_output) in cases {
        process_log_line(
            line,
            &mut log_file,
            "TEST",
            "S1-B1-T1",
            &mut suppressing_error,
            &mut critical_error,
            &mut last_line,
        );
        assert_eq!(
            suppressing_error, expect_suppressing,
            "Failed on line: {}",
            line
        );
    }
}

#[tokio::test]
async fn test_spawn_agent_with_model() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    unsafe {
        std::env::set_var("FORGE_MODEL", "gpt-4");
    }

    let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_ok());

    unsafe {
        std::env::remove_var("FORGE_MODEL");
    }
}

#[tokio::test]
async fn test_spawn_agent_with_extra_instruction() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let mut config = create_test_config(path, global_id);
    config.extra_instruction = Some("Test instruction");

    let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_spawn_agent_interactive() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let mut config = create_test_config(path, global_id);
    config.is_interactive = true;

    let executor = MockExecutor::new(true);
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_ok());

    let mut config = create_test_config(path, global_id);
    config.is_interactive = true;
    let executor = MockExecutor::new(false);
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);
    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_spawn_agent_critical_error_from_log() {
    let _guard = SERIAL_TEST.lock().await;
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T06";
    let config = create_test_config(path, global_id);

    // Mock an agent that exits with 0 but prints a critical error
    let executor = MockExecutor::new(true).with_stdout(
        "E0605 21:10:18.368523 25743 log.go:398] RESOURCE_EXHAUSTED: Individual quota reached.\n",
    );
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let result = spawn_agent(&executor, config, shutdown_rx).await;
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("RESOURCE_EXHAUSTED"));
    assert!(err.contains("SMITH: "));
}
