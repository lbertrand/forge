use super::setup_test_hierarchy;
use crate::commands::work::orchestrator::run_with_writer_inner;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry::{Task, write_task};
use tempfile::tempdir;

use crate::commands::work::worker::MockExecutor;

#[tokio::test]
async fn test_orchestrator_promotes_task() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    write_task(&task_path, &task, None).unwrap();

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"n\n"); // Decline spawning after promotion
    // The governor should promote the task and then prompt for spawn.
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let executor = MockExecutor::new(true);
    let _ = run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Promoted 1 tasks to READY"));

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
}
