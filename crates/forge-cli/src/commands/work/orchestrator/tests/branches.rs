use super::*;
use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{Task, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;

#[tokio::test]
async fn test_orchestrator_main_loop_branches() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    // Create a task that triggers the branch logic
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Pending, // Must be Pending for write_task
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.json");
    write_task(&task_path, &task, None).unwrap();

    // Set status to Proposed via pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Proposed).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    // Run briefly
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let _ = run_with_writer(path, &mut buffer, 1, 1, false, false, shutdown_rx).await;

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("PROPOSED"));
}
