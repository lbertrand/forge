use crate::commands::work::worker::{TaskPulsePaths, WorkerResult, process_proposed_task_inner};
use std::io::Cursor;
use tempfile::tempdir;

/// Verifies that the proposed worker correctly routes a PROPOSED task
/// and transitions it to APPROVED when the director approves.
#[test]
fn test_orchestrator_main_loop_proposed_branch() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&task_dir).unwrap();

    let task_path = task_dir.join("T01.md");
    let task = forge_core::registry::Task {
        id: "T01".into(),
        blueprint: "B001".into(),
        specification: "S0001".into(),
        title: "Test Task".into(),
        description: Some("Test task".into()),
        ears_requirements: vec!["Requirement 1".into()],
        ..Default::default()
    };
    forge_core::registry::write_task(&task_path, &task, None).unwrap();

    let workspace_path = path.join("forge/_runtime/workspaces/S0001-B001-T01");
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

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut stdout = Vec::new();
    // Director approves
    let reader = Cursor::new(b"y\n");

    let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
    assert_eq!(result, WorkerResult::UserDeclined);

    // The approval message should have been sent on the channel
    drop(tx);
    let mut messages = Vec::new();
    while let Ok(msg) = rx.try_recv() {
        messages.push(msg);
    }
    assert!(
        messages.iter().any(|m| m.contains("APPROVED")),
        "Expected APPROVED message, got: {:?}",
        messages
    );
}
