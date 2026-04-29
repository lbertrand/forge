use crate::commands::work::worker::{TaskPulsePaths, WorkerResult, process_proposed_task_inner};
use forge_core::registry::TaskStatus;
use std::io::Cursor;
use tempfile::tempdir;

#[test]
fn test_orchestrator_handles_proposed_task_approve() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal task hierarchy
    let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join("T01.json");
    let task_json = serde_json::json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    std::fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = path.join("forge/.runtime/workspaces/S0001-B001-T01");
    std::fs::create_dir_all(&workspace_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: &path,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut stdout = Vec::new();
    // Simulate director typing "y"
    let reader = Cursor::new(b"y\n");

    let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
    assert_eq!(result, WorkerResult::Success);

    // Task should now be Approved
    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Approved);
}

#[test]
fn test_orchestrator_handles_proposed_task_decline() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join("T01.json");
    let task_json = serde_json::json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "Test Task",
        "status": "PROPOSED",
        "description": "Test task",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    std::fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let workspace_path = path.join("forge/.runtime/workspaces/S0001-B001-T01");
    std::fs::create_dir_all(&workspace_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: &path,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: &workspace_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut stdout = Vec::new();
    // Simulate director typing "n"
    let reader = Cursor::new(b"n\n");

    let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
    assert_eq!(result, WorkerResult::UserDeclined);
}
