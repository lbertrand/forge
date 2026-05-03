use super::setup_test_hierarchy;
use crate::commands::work::orchestrator::run_with_writer_inner;
use forge_core::registry::{Task, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_stuck_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    crate::commands::work::tests::setup_mock_gemini(&path, 0);

    // Create a STUCK task
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Pending, // Must be Pending for write_task
        ..Default::default()
    };
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T01.md");
    write_task(&task_path, &task, None).unwrap();

    // Set status to Stuck via pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Stuck).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    // Should return Ok and stop loop because escalation returns Result<()>
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");
    let result = run_with_writer_inner(path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Task is STUCK. Spawning Planner for crisis resolution."));
    assert!(output.contains("Spawning PLANNER for STUCK task resolution..."));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
