use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_shutdown_signal() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a READY task
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let task_path = b_dir.join("T01.md");
    let task = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut buffer = Vec::new();
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");
    let executor = MockExecutor::new(true);

    // Send shutdown signal BEFORE the loop starts
    let _ = tx.send(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Shutdown requested by user"));
}
