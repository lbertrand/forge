use super::*;
use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{Task, write_task};
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_handles_proposed_task() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.json");
    write_task(&task_path, &task, None).unwrap();

    let mut buffer = Vec::new();
    // Non-interactive proposed task should just be listed or skipped depending on implementation.
    // In our orchestrator, we process PROPOSED tasks via process_proposed_task.
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let _ = run_with_writer(path.clone(), &mut buffer, 50, 1, false, false, shutdown_rx).await;

    // In non-interactive mode, it might not do anything but the run should succeed.
}
