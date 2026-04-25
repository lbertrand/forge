use crate::commands::work::worker::{TaskPulsePaths, WorkerResult, process_proposed_task_inner};
use forge_core::registry::{Task, TaskStatus, write_task};
use std::io::Cursor;
use tempfile::tempdir;

/// Verifies the proposed worker handles the full approve flow including
/// the channel message, covering the proposed task loop path.
#[test]
fn test_orchestrator_proposed_task_loop() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let task_dir = path.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    let task_path = task_dir.join("T1.json");
    write_task(&task_path, &task, None).unwrap();

    let workspace_path = path.join("forge/.runtime/workspaces/S1-B1-T1");
    std::fs::create_dir_all(&workspace_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: &path,
        task_id: "T1",
        global_id: "S1-B1-T1",
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut stdout = Vec::new();
    // Director approves
    let reader = Cursor::new(b"y\n");

    let res = process_proposed_task_inner(paths, &tx, true, &mut stdout, reader);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Success);

    // Task should be approved
    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Approved);
}
