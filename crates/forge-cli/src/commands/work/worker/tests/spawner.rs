use crate::commands::work::worker::tests::setup_agent_assets;
use crate::commands::work::worker::tests::setup_mock_gemini;
use crate::commands::work::worker::{
    MockExecutor, RealExecutor, SpawnConfig, process_log_line, spawn_agent,
};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::time::Duration;
use tempfile::tempdir;

fn create_test_config<'a>(path: &'a std::path::Path, global_id: &'a str) -> SpawnConfig<'a> {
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
        timeout_minutes: None,
    }
}

#[tokio::test]
async fn test_spawn_agent_mock_success() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    let executor = MockExecutor::new(true).with_stdout("Hello from mock agent\npulse COMPLETED\n");

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_ok());
    assert_eq!(
        executor
            .call_count
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );

    // Verify log file was created and contains the output
    let log_dir = path.join("forge/_runtime/tasks").join(global_id);
    let logs = fs::read_dir(log_dir).unwrap();
    let mut found_log = false;
    for entry in logs {
        let content = fs::read_to_string(entry.unwrap().path()).unwrap();
        if content.contains("Hello from mock agent") {
            found_log = true;
        }
    }
    assert!(found_log);
}

#[tokio::test]
async fn test_spawn_agent_mock_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    // Mock that hangs for 7 seconds, so the 5-second timeout check interval fires
    let executor = MockExecutor::new(true).with_delay(Duration::from_secs(7));

    unsafe {
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
    }

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("silence timeout"));

    unsafe {
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_mock_failure() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    let executor = MockExecutor::new(false) // Exit status 1
        .with_stdout("Error occurred\npulse FAILED\n");

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("exited with status"));
}

#[tokio::test]
async fn test_spawn_agent_real_integration() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";

    setup_mock_gemini(path, 0);
    setup_agent_assets(path);

    let ws = path.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let config = create_test_config(path, global_id);
    let executor = RealExecutor;

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_shutdown() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    let executor = MockExecutor::new(true).with_delay(Duration::from_secs(2));

    let (tx, rx) = tokio::sync::watch::channel(false);

    let spawn_fut = spawn_agent(&executor, config, rx);

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        tx.send(true).unwrap();
    });

    let res = spawn_fut.await;
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "Shutdown requested by user");
}

#[tokio::test]
async fn test_process_log_line_exhaustive() {
    let temp = tempdir().unwrap();
    let mut log_file = Some(fs::File::create(temp.path().join("test.log")).unwrap());
    let mut suppressing_error = false;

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
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    unsafe {
        std::env::set_var("FORGE_MODEL", "gpt-4");
    }

    let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_MODEL");
    }
}

#[tokio::test]
async fn test_spawn_agent_hard_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    unsafe {
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "1");
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "10");
    }

    let executor = MockExecutor::new(true).with_delay(Duration::from_secs(7));

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_log_file_watching() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    unsafe {
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "3");
    }

    let executor = MockExecutor::new(true).with_delay(Duration::from_secs(8));

    let (_tx, rx) = tokio::sync::watch::channel(false);

    let ws_path = path.to_path_buf();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let log_file = ws_path.join("activity.log");
        fs::write(log_file, "some activity").unwrap();
    });

    let res = spawn_agent(&executor, config, rx).await;
    res.expect("spawn_agent failed in log_file_watching test");

    unsafe {
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_stdout_error() {
    use crate::commands::work::worker::executor::{AgentExecutor, AgentProcess, SpawnConfig};
    use anyhow::Result;
    use tokio::io::AsyncRead;

    struct ErrorReader;
    impl AsyncRead for ErrorReader {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Err(std::io::Error::other("mock error")))
        }
    }

    struct ErrorExecutor;
    impl AgentExecutor for ErrorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = { unsafe { std::mem::transmute(0i32) } };

            tx.send(Ok(status)).unwrap();

            Ok(AgentProcess {
                stdout: Some(Box::new(tokio::io::BufReader::new(ErrorReader))),
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_test_config(path, "S1-B1-T1");

    let executor = ErrorExecutor;
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_spawn_agent_no_readers() {
    use crate::commands::work::worker::executor::{AgentExecutor, AgentProcess, SpawnConfig};
    use anyhow::Result;

    struct EmptyExecutor;
    impl AgentExecutor for EmptyExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = { unsafe { std::mem::transmute(0i32) } };

            tx.send(Ok(status)).unwrap();

            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_test_config(path, "S1-B1-T1");

    let executor = EmptyExecutor;
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_spawn_agent_stderr_output() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_test_config(path, "S1-B1-T1");

    let executor = MockExecutor::new(true).with_stderr("Error from mock agent\n");

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_ok());
}

#[tokio::test]
async fn test_spawn_agent_stderr_error() {
    use crate::commands::work::worker::executor::{AgentExecutor, AgentProcess, SpawnConfig};
    use anyhow::Result;
    use tokio::io::AsyncRead;

    struct ErrorReader;
    impl AsyncRead for ErrorReader {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Err(std::io::Error::other("mock error")))
        }
    }

    struct ErrorExecutor;
    impl AgentExecutor for ErrorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = { unsafe { std::mem::transmute(0i32) } };

            tx.send(Ok(status)).unwrap();

            Ok(AgentProcess {
                stdout: None,
                stderr: Some(Box::new(tokio::io::BufReader::new(ErrorReader))),
                exit_status: rx,
            })
        }
    }

    let temp = tempdir().unwrap();
    let path = temp.path();
    let config = create_test_config(path, "S1-B1-T1");

    let executor = ErrorExecutor;
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_spawn_agent_targeted_log_tailing() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let global_id = "S0001-B001-T01";
    let config = create_test_config(path, global_id);

    // 1. Create a "stale" log file that should NOT be in the error message
    let runtime_dir = path.join("forge/_runtime/tasks").join(global_id);
    fs::create_dir_all(&runtime_dir).unwrap();
    let stale_log = runtime_dir.join("agent_foreman_old.log");
    fs::write(
        &stale_log,
        "This is old stale content that should be ignored",
    )
    .unwrap();

    // 2. Run a failing agent
    let executor = MockExecutor::new(false).with_stdout("New failing agent content\n");

    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = spawn_agent(&executor, config, rx).await;

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();

    // 3. Verify the error message contains the NEW content but not the STALE content
    assert!(err_msg.contains("New failing agent content"));
    assert!(!err_msg.contains("stale content"));
    assert!(err_msg.contains("Tail from"));
    // Ensure it points to the new agent log, not the stale one
    assert!(err_msg.contains("agent_smith_"));
    assert!(!err_msg.contains("agent_foreman_old.log"));
}
