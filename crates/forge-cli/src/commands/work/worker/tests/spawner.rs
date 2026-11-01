use crate::commands::work::worker::executor::{MockExecutor, SpawnConfig};
use crate::commands::work::worker::{process_log_line, spawn_agent};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
use tokio::sync::watch;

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
        pulse_timeout_seconds: None,
        silence_timeout_seconds: None,
        model: None,
        effort: None,
    }
}

mod when_spawning_agent {
    use super::*;

    #[tokio::test]
    async fn should_succeed_when_underlying_process_completes() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T01";
        let config = create_test_config(project_path, global_id);

        let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        assert!(result.is_ok());

        // Verify log file creation
        let runtime_dir = project_path.join("forge/_runtime/tasks").join(global_id);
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
    async fn should_route_ndjson_stream_events_through_stream_processor() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0024-B001-T03";
        let config = create_test_config(project_path, global_id);

        let ndjson_event = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"call_mcp_tool","tool_info":{"parameters":{"ServerName":"furnace","ToolName":"write_task_definition","Arguments":{"specification_id":"S0024","blueprint_id":"B001","task_id":"T03"}}}}}"#;
        let stdout = format!("{ndjson_event}\npulse COMPLETED\n");

        let executor = MockExecutor::new(true).with_stdout(&stdout);
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        assert!(result.is_ok());

        let runtime_dir = project_path.join("forge/_runtime/tasks").join(global_id);
        let logs: Vec<_> = fs::read_dir(runtime_dir)
            .unwrap()
            .map(|r| r.unwrap().path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("log"))
            .collect();
        assert!(!logs.is_empty());

        let log_content = fs::read_to_string(&logs[0]).unwrap();
        assert!(log_content.contains(ndjson_event));
        assert!(log_content.contains("pulse COMPLETED"));
    }

    #[tokio::test]
    async fn should_fail_when_underlying_process_fails() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T02";
        let config = create_test_config(project_path, global_id);

        let executor = MockExecutor::new(false).with_stderr("Error occurred\n");
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        let error_message = result.unwrap_err().to_string();
        assert!(error_message.contains("SMITH subagent exited with status"));
        assert!(error_message.contains("Error occurred"));
    }

    #[tokio::test]
    async fn should_fail_on_pulse_timeout() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T03";
        let mut config = create_test_config(project_path, global_id);
        config.pulse_timeout_seconds = Some(1);

        let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_secs(3));
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        let error_message = result.unwrap_err().to_string();
        assert!(error_message.contains("timed out"));
    }

    #[tokio::test]
    async fn should_fail_on_silence_timeout() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T04";
        let mut config = create_test_config(project_path, global_id);
        config.silence_timeout_seconds = Some(1);

        let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_secs(3));
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        let error_message = result.unwrap_err().to_string();
        assert!(error_message.contains("silence timeout"));
    }

    #[tokio::test]
    async fn should_fail_on_requested_shutdown() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T05";
        let config = create_test_config(project_path, global_id);

        let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_secs(3));
        let (shutdown_sender, shutdown_receiver) = watch::channel(false);

        let spawn_future = spawn_agent(&executor, config, shutdown_receiver);
        let shutdown_future = async {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            shutdown_sender.send(true).unwrap();
        };

        let (result, ()) = tokio::join!(spawn_future, shutdown_future);

        let error_message = result.unwrap_err().to_string();
        assert!(error_message.contains("Shutdown requested"));
    }

    #[tokio::test]
    async fn should_succeed_with_model_configured() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T01";
        let mut config = create_test_config(project_path, global_id);
        config.model = Some("gpt-4");

        let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_succeed_with_extra_instruction() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T01";
        let mut config = create_test_config(project_path, global_id);
        config.extra_instruction = Some("Test instruction");

        let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED\n");
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_handle_interactive_mode_execution() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T01";

        // GIVEN config is interactive and mock succeeds
        let mut config = create_test_config(project_path, global_id);
        config.is_interactive = true;

        let executor = MockExecutor::new(true);
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        assert!(result.is_ok());

        // GIVEN config is interactive and mock fails
        let mut config = create_test_config(project_path, global_id);
        config.is_interactive = true;
        let executor = MockExecutor::new(false);
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);
        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn should_fail_on_critical_error_printed_to_log() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        let global_id = "S0001-B001-T06";
        let config = create_test_config(project_path, global_id);

        // Mock an agent that exits with 0 but prints a critical error
        let executor = MockExecutor::new(true).with_stdout(
            "E0605 21:10:18.368523 25743 log.go:398] RESOURCE_EXHAUSTED: Individual quota reached.\n",
        );
        let (_shutdown_sender, shutdown_receiver) = watch::channel(false);

        let result = spawn_agent(&executor, config, shutdown_receiver).await;
        let error_message = result.unwrap_err().to_string();
        assert!(error_message.contains("RESOURCE_EXHAUSTED"));
        assert!(error_message.contains("SMITH: "));
    }
}

mod when_processing_log_lines_exhaustively {
    use super::*;

    #[tokio::test]
    async fn should_properly_toggle_suppression_and_filtering() {
        let temp_dir = tempdir().unwrap();
        let mut log_file_writer = Some(fs::File::create(temp_dir.path().join("test.log")).unwrap());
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
            ("YOLO MODE active", false, false),         // Filtered
            ("Cached credentials found", false, false), // Filtered
            ("Automatically approved", false, false),   // Filtered
            ("jsonrpc request", false, false),          // Filtered
            ("executing tool: write_file", false, false), // Filtered
            ("● Tool called", false, false),            // Filtered
            ("pulse FINISHED", false, false),           // Filtered
            ("pulse COMPLETED", false, false),          // Filtered
            ("pulse FAILED", false, false),             // Filtered
            ("SomeFunction()", false, false),           // Filtered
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
                &mut log_file_writer,
                "TEST",
                "S1-B1-T1",
                &mut suppressing_error,
                &mut critical_error,
                &mut last_line,
            );
            assert_eq!(
                suppressing_error, expect_suppressing,
                "Failed on line: {line}"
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
                &mut log_file_writer,
                "TEST",
                "S1-B1-T1",
                &mut suppressing_error,
                &mut critical_error,
                &mut last_line,
            );
            assert_eq!(
                suppressing_error, expect_suppressing,
                "Failed on line: {line}"
            );
        }
    }
}
