use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_mid_loop_shutdown() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create TWO READY tasks
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");

    let task1_path = b_dir.join("T01.md");
    let task1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task1_path, &task1, None).unwrap();

    let task2_path = b_dir.join("T02.md");
    let task2 = registry::Task {
        id: "T02".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task2_path, &task2, None).unwrap();

    let mut pulse = forge_core::registry::TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    pulse.context = Some(context.clone());
    pulse.write(&path, "S0001-B001-T01").unwrap();
    pulse.write(&path, "S0001-B001-T02").unwrap();

    // Make MockExecutor delay so we can send the signal while it's executing the first task
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(50));

    let mut buffer = Vec::new();
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // Provide "Y\n" to approve the first task
    let reader = std::io::Cursor::new(b"Y\n");

    let tx_clone = tx.clone();
    tokio::spawn(async move {
        // Send shutdown signal while the first task is running
        tokio::time::sleep(tokio::time::Duration::from_millis(60)).await;
        let _ = tx_clone.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}
