use crate::commands::work::worker::proposed::process_proposed_task_inner;
use crate::commands::work::worker::{TaskPulsePaths, WorkerResult};
use std::io::Cursor;
use tempfile::tempdir;

#[tokio::test]
async fn test_process_proposed_task_inner_unknown_choice() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_path = root.join("task.md");
    let blueprint_path = root.join("blueprint.md");
    let specification_path = root.join("specification.md");

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        task_path: &task_path,
        blueprint_path: Some(&blueprint_path),
        specification_path: Some(&specification_path),
        vision_path: None,
        workspace_path: root,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut writer = Vec::new();
    let reader = Cursor::new(b"unknown\n");

    let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

    assert_eq!(result, WorkerResult::UserDeclined);
    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("User declined to approve"));
}

#[tokio::test]
async fn test_process_proposed_task_inner_empty_feedback() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_path = root.join("task.md");

    let pulse_dir = root.join("forge/.runtime/tasks/S0001-B001-T01");
    std::fs::create_dir_all(&pulse_dir).unwrap();
    std::fs::write(
        pulse_dir.join("pulse.json"),
        r#"{"context":{"phase":"PROPOSED","rework_count":0}}"#,
    )
    .unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: root,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut writer = Vec::new();
    let reader = Cursor::new(b"r\n\n");

    std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

    let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

    assert_eq!(result, WorkerResult::Success);
}

#[tokio::test]
async fn test_process_proposed_task_inner_decline() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_path = root.join("task.md");

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: root,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut writer = Vec::new();
    let reader = Cursor::new(b"n\n");

    let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

    assert_eq!(result, WorkerResult::UserDeclined);
    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("User declined to approve"));
}

#[tokio::test]
async fn test_process_proposed_task_inner_approve_yes() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let registry_dir = root.join("forge/registry");
    std::fs::create_dir_all(&registry_dir).unwrap();

    let task_path = registry_dir.join("task.md");
    std::fs::write(&task_path, "# T01\n\nStatus: Proposed").unwrap();

    // Create manifest
    let manifest = r#"{"project":"T","version":"1","specifications":[]}"#;
    std::fs::write(registry_dir.join("manifest.json"), manifest).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        task_path: &task_path,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: root,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut writer = Vec::new();
    let reader = Cursor::new(b"yes\n");

    let result = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();

    assert_eq!(result, WorkerResult::UserDeclined);
    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Task APPROVED"));
}
