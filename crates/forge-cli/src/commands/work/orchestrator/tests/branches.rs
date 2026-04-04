use super::*;
use crate::commands::work::orchestrator::run_with_writer;
use crate::commands::work::orchestrator::tests::*;
use forge_core::registry::{Task, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;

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
        status: TaskStatus::Proposed, // Will hit proposed_ids logic
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.json");
    write_task(&task_path, &task).unwrap();

    let mut buffer = Vec::new();
    // Run briefly
    let _ = run_with_writer(path, false, false, 1, 1, &mut buffer).await;
    
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("PROPOSED"));
}
