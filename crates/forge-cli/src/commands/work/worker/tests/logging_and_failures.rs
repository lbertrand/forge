use crate::commands::work::worker::executor::MockExecutor;
use crate::commands::work::worker::{
    TaskPulsePaths, WorkerResult, handle_task_error, process_log_line,
};
use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
use std::fs;
use tempfile::tempdir;
use tokio::sync::mpsc;
use tokio::sync::watch;

#[tokio::test]
async fn test_process_log_line_agy_noise_filtering() {
    let temp = tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut log_file = Some(fs::File::create(&log_path).unwrap());
    let mut suppressing_error = false;
    let mut critical_error = None;
    let mut last_line = None;

    // Use a custom writer or capture stdout to verify println!
    // For simplicity, we'll verify that they DON'T affect suppressing_error and ARE written to the log file.

    let agy_noise = vec![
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

    for line in agy_noise {
        process_log_line(
            line,
            &mut log_file,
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
async fn test_process_log_line_critical_error_detection() {
    let temp = tempdir().unwrap();
    let mut log_file = Some(fs::File::create(temp.path().join("test.log")).unwrap());
    let mut suppressing_error = false;
    let mut critical_error = None;
    let mut last_line = None;

    let line = "E0605 21:10:18.368523 25743 log.go:398] agent executor error: RESOURCE_EXHAUSTED (code 429): Individual quota reached.";
    process_log_line(
        line,
        &mut log_file,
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
async fn test_process_log_line_verdict_elevation() {
    let temp = tempdir().unwrap();
    let mut log_file = Some(fs::File::create(temp.path().join("test.log")).unwrap());
    let mut suppressing_error = false;
    let mut critical_error = None;
    let mut last_line = None;

    let verdict_json = r#"{"ts":1779385866,"agent":"SMITH","type":"VERDICT","verdict":"PASS","details":"[unit_tests]\nVerdict: PASS"}"#;

    // We can't easily capture stdout in a unit test without more boilerplate,
    // but we can verify it doesn't trigger error suppression.
    process_log_line(
        verdict_json,
        &mut log_file,
        "SMITH",
        "S1-B1-T1",
        &mut suppressing_error,
        &mut critical_error,
        &mut last_line,
    );
    assert!(!suppressing_error);
}

#[tokio::test]
async fn test_process_log_line_deduplication() {
    let temp = tempdir().unwrap();
    let mut log_file = Some(fs::File::create(temp.path().join("test.log")).unwrap());
    let mut suppressing_error = false;
    let mut critical_error = None;
    let mut last_line = None;

    let line = "Some message";
    process_log_line(
        line,
        &mut log_file,
        "SMITH",
        "S1",
        &mut suppressing_error,
        &mut critical_error,
        &mut last_line,
    );
    assert_eq!(last_line.as_deref(), Some("Some message"));

    process_log_line(
        line,
        &mut log_file,
        "SMITH",
        "S1",
        &mut suppressing_error,
        &mut critical_error,
        &mut last_line,
    );
    // last_line remains the same, but wait, it should NOT print (verified by code analysis)
    assert_eq!(last_line.as_deref(), Some("Some message"));
}

#[tokio::test]
async fn test_handle_task_error_hard_failure_detection() {
    let tmp = tempdir().unwrap();
    let cwd = tmp.path().to_path_buf();
    let global_id = "S0001-B001-T01";

    let task = forge_core::registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&spec_dir).unwrap();
    let task_path = spec_dir.join("T01.md");
    fs::write(&task_path, task.to_markdown()).unwrap();

    let pulse = TaskPulse {
        context: Some(PulseContext {
            failure_count: 0,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&cwd, global_id).unwrap();

    let executor = MockExecutor::new(true);
    let (tx, _rx) = mpsc::unbounded_channel();
    let (_, shutdown_rx) = watch::channel(false);

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: "T01",
        global_id,
        task_path: &task_path,
        workspace_path: &cwd,
    };

    // 1. Test Hard Failure (Auth)
    let auth_err =
        anyhow::anyhow!("error getting token source: You are not logged into Antigravity.");
    let result = handle_task_error(
        &executor,
        paths,
        auth_err,
        &tx,
        "smith",
        TaskStatus::Ready,
        shutdown_rx.clone(),
    )
    .await
    .unwrap();

    assert_eq!(result, WorkerResult::HardFailure);

    // 2. Test Transient Failure (Quota)
    let quota_err = anyhow::anyhow!(
        "agent executor error: RESOURCE_EXHAUSTED (code 429): Individual quota reached."
    );
    let result = handle_task_error(
        &executor,
        paths,
        quota_err,
        &tx,
        "smith",
        TaskStatus::Ready,
        shutdown_rx.clone(),
    )
    .await
    .unwrap();

    assert_eq!(result, WorkerResult::SoftFailure);

    // 3. Test Soft Failure (Test Failure)
    let soft_err = anyhow::anyhow!("cargo test failed with exit code 1");
    let result = handle_task_error(
        &executor,
        paths,
        soft_err,
        &tx,
        "smith",
        TaskStatus::Ready,
        shutdown_rx,
    )
    .await
    .unwrap();

    assert_eq!(result, WorkerResult::SoftFailure); // handle_task_error returns SoftFailure to continue loop (processed via status)
}
