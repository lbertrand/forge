use crate::commands::work::worker::executor::MockExecutor;
use crate::commands::work::worker::{
    TaskPulsePaths, WorkerResult, handle_task_error, process_log_line,
};
use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
use std::fs;
use tempfile::tempdir;
use tokio::sync::mpsc;
use tokio::sync::watch;

mod when_processing_log_lines {
    use super::*;

    #[tokio::test]
    async fn should_filter_noise_and_write_to_log_file() {
        let temp_dir = tempdir().unwrap();
        let log_path = temp_dir.path().join("test.log");
        let mut log_file_writer = Some(fs::File::create(&log_path).unwrap());
        let mut suppressing_error = false;
        let mut critical_error = None;
        let mut last_line = None;

        let antigravity_noise = vec![
            "I0529 23:21:19.368990 43395 server.go:1306] Info log",
            "W0529 23:21:19.760280 43395 launchmanager.go:69] Warning log",
            "E0529 23:21:19.769072 43395 log.go:398] Error log",
            "silent auth succeeded",
            "telemetry propagation",
            "experiments refreshed",
            "OAuth: authenticated successfully",
            "jsonrpc request",
            "v1internal:loadCodeAssist",
            "Trace: 0xebf144abdbe6df84",
        ];

        for line in antigravity_noise {
            process_log_line(
                line,
                &mut log_file_writer,
                "SMITH",
                "S1-B1-T1",
                &mut suppressing_error,
                &mut critical_error,
                &mut last_line,
            );
            assert!(
                !suppressing_error,
                "Noise line triggered suppression: {}",
                line
            );
        }

        // Verify all noise was written to the log file even if filtered from sysout
        let log_content = fs::read_to_string(&log_path).unwrap();
        assert!(log_content.contains("Info log"));
        assert!(log_content.contains("silent auth succeeded"));
    }

    #[tokio::test]
    async fn should_detect_critical_agent_executor_error() {
        let temp_dir = tempdir().unwrap();
        let mut log_file_writer = Some(fs::File::create(temp_dir.path().join("test.log")).unwrap());
        let mut suppressing_error = false;
        let mut critical_error = None;
        let mut last_line = None;

        let line = "E0605 21:10:18.368523 25743 log.go:398] agent executor error: RESOURCE_EXHAUSTED (code 429): Individual quota reached.";
        process_log_line(
            line,
            &mut log_file_writer,
            "SMITH",
            "S1-B1-T1",
            &mut suppressing_error,
            &mut critical_error,
            &mut last_line,
        );

        assert!(critical_error.is_some());
        assert!(critical_error.unwrap().contains("RESOURCE_EXHAUSTED"));
    }

    #[tokio::test]
    async fn should_parse_verdict_without_suppressing_errors() {
        let temp_dir = tempdir().unwrap();
        let mut log_file_writer = Some(fs::File::create(temp_dir.path().join("test.log")).unwrap());
        let mut suppressing_error = false;
        let mut critical_error = None;
        let mut last_line = None;

        let verdict_json = r#"{"ts":1779385866,"agent":"SMITH","type":"VERDICT","verdict":"PASS","details":"[unit_tests]\nVerdict: PASS"}"#;

        process_log_line(
            verdict_json,
            &mut log_file_writer,
            "SMITH",
            "S1-B1-T1",
            &mut suppressing_error,
            &mut critical_error,
            &mut last_line,
        );
        assert!(!suppressing_error);
    }

    #[tokio::test]
    async fn should_deduplicate_repeated_messages() {
        let temp_dir = tempdir().unwrap();
        let mut log_file_writer = Some(fs::File::create(temp_dir.path().join("test.log")).unwrap());
        let mut suppressing_error = false;
        let mut critical_error = None;
        let mut last_line = None;

        let line = "Some message";
        process_log_line(
            line,
            &mut log_file_writer,
            "SMITH",
            "S1",
            &mut suppressing_error,
            &mut critical_error,
            &mut last_line,
        );
        assert_eq!(last_line.as_deref(), Some("Some message"));

        process_log_line(
            line,
            &mut log_file_writer,
            "SMITH",
            "S1",
            &mut suppressing_error,
            &mut critical_error,
            &mut last_line,
        );
        assert_eq!(last_line.as_deref(), Some("Some message"));
    }
}

mod when_handling_task_errors {
    use super::*;

    macro_rules! setup_test {
        ($temp_dir:ident, $cwd:ident, $task_path:ident, $paths:ident, $executor:ident, $sender:ident, $shutdown_receiver:ident) => {
            let $temp_dir = tempdir().unwrap();
            let $cwd = $temp_dir.path().to_path_buf();
            let global_id = "S0001-B001-T01";

            let task = forge_core::registry::Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
                status: TaskStatus::InProgress,
                ..Default::default()
            };
            let specification_dir =
                $cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            fs::create_dir_all(&specification_dir).unwrap();
            let $task_path = specification_dir.join("T01.md");
            fs::write(&$task_path, task.to_markdown()).unwrap();

            let pulse = TaskPulse {
                context: Some(PulseContext {
                    failure_count: 0,
                    ..Default::default()
                }),
                ..Default::default()
            };
            pulse.write(&$cwd, global_id).unwrap();

            let $executor = MockExecutor::new(true);
            let ($sender, _receiver) = mpsc::unbounded_channel();
            let (_, $shutdown_receiver) = watch::channel(false);

            let $paths = TaskPulsePaths {
                cwd: &$cwd,
                task_id: "T01",
                global_id,
                task_path: &$task_path,
                workspace_path: &$cwd,
            };
        };
    }

    #[tokio::test]
    async fn should_classify_auth_errors_as_soft_failures() {
        setup_test!(
            temp_dir,
            cwd,
            task_path,
            paths,
            executor,
            sender,
            shutdown_receiver
        );
        let authentication_error =
            anyhow::anyhow!("error getting token source: You are not logged into Antigravity.");

        let result = handle_task_error(
            &executor,
            paths,
            authentication_error,
            &sender,
            "smith",
            TaskStatus::Ready,
            shutdown_receiver,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);
    }

    #[tokio::test]
    async fn should_classify_bad_gateway_errors_as_soft_failures() {
        setup_test!(
            temp_dir,
            cwd,
            task_path,
            paths,
            executor,
            sender,
            shutdown_receiver
        );
        let quota_error = anyhow::anyhow!("502 Bad Gateway");

        let result = handle_task_error(
            &executor,
            paths,
            quota_error,
            &sender,
            "smith",
            TaskStatus::Ready,
            shutdown_receiver,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);
    }

    #[tokio::test]
    async fn should_classify_test_failures_as_soft_failures() {
        setup_test!(
            temp_dir,
            cwd,
            task_path,
            paths,
            executor,
            sender,
            shutdown_receiver
        );
        let soft_failure_error = anyhow::anyhow!("cargo test failed with exit code 1");

        let result = handle_task_error(
            &executor,
            paths,
            soft_failure_error,
            &sender,
            "smith",
            TaskStatus::Ready,
            shutdown_receiver,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);
    }
}
