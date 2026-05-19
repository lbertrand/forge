use super::{setup_furnace_lock, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use forge_core::registry::{FindingLogEntry, FindingType, Task, TaskPulse, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_ghost_pass_recovery() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_furnace_lock(&path);

    // Set up mock gemini that returns 1 (failure)
    crate::commands::work::tests::setup_mock_gemini(&path, 1);

    // Git repo required for workspace provisioning
    use std::process::Command;
    Command::new("git")
        .arg("init")
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "Test"])
        .current_dir(&path)
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git")
        .args(["add", "."])
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "init"])
        .current_dir(&path)
        .output()
        .unwrap();

    // Create a READY task
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    write_task(&task_path, &task, None).unwrap();

    // Simulate a GHOST PASS: Smith writes PASS but crashes (mock gemini returns 1)
    let findings_dir = path.join("forge/.runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&findings_dir).unwrap();
    let entry = FindingLogEntry {
        timestamp_secs: 123456,
        agent: "smith".to_string(),
        entry_type: FindingType::Verdict,
        verdict: Some("PASS".to_string()),
        details: "Work complete".to_string(),
        data: None,
        extra: std::collections::BTreeMap::new(),
    };
    let line = serde_json::to_string(&entry).unwrap() + "\n";
    fs::write(findings_dir.join("findings.log"), line).unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");

    // Run orchestrator. It should detect Ghost Pass, NOT increment failure_count, and move pulse to Idle.
    let executor = crate::commands::work::worker::MockExecutor::new(true);
    let _ = run_with_writer_inner(
        &executor,
        path.to_path_buf(),
        &mut buffer,
        reader,
        shutdown_rx,
    )
    .await;

    let pulse = TaskPulse::read(&path, "S0001-B001-T01").unwrap();
    let ctx = pulse.context.unwrap();

    // VERIFY: Failure count should be 0 because of Ghost Pass
    assert_eq!(
        ctx.failure_count, 0,
        "Failure count should NOT have incremented on Ghost Pass"
    );

    // VERIFY: Pulse phase should be Idle (ready for recovery)
    assert_eq!(ctx.phase, forge_core::registry::PulsePhase::Idle);

    // VERIFY: Task status remains Ready (or InProgress, but fallback_status was Ready)
    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Ready);

    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("GHOST PASS DETECTED"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
