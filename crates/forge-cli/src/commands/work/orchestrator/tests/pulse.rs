use super::*;
use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{Task, write_task};
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_pulse_cycle() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.json");
    write_task(&task_path, &task, None).unwrap();

    let mut buffer = Vec::new();
    let result = run_with_writer(path, false, false, 1, 50, &mut buffer).await;
    assert!(result.is_ok());
}
