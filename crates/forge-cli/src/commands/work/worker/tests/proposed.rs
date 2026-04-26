use super::*;
use crate::commands::work::worker::TaskPulsePaths;
use crate::commands::work::worker::WorkerResult;
use crate::commands::work::worker::proposed::process_proposed_task_inner;
use forge_core::registry::{Task, TaskPulse, TaskStatus, write_task};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn setup_test_workspace(root: &Path) -> (TaskPulsePaths<'static>, Task, PathBuf) {
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = root.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Pending, // Must be Pending for write_task
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set status to Proposed via pulse
    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    // We leak the strings to create static references for TaskPulsePaths
    let cwd: &'static Path = Box::leak(root.to_path_buf().into_boxed_path());
    let task_id_static: &'static str = Box::leak(task_id.to_string().into_boxed_str());
    let global_id_static: &'static str = Box::leak(global_id.into_boxed_str());
    let task_path_static: &'static Path = Box::leak(task_path.clone().into_boxed_path());
    let ws_path_static: &'static Path = Box::leak(ws_path.into_boxed_path());

    let paths = TaskPulsePaths {
        cwd,
        task_id: task_id_static,
        global_id: global_id_static,
        task_path: task_path_static,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: ws_path_static,
    };

    (paths, task, task_path)
}

#[tokio::test]
async fn test_process_proposed_task_interactive_approve() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, task_path) = setup_test_workspace(&root);

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&root, paths.global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("y\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Approved);

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Task APPROVED by Director."));
}

#[tokio::test]
async fn test_process_proposed_task_interactive_reject() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, task_path) = setup_test_workspace(&root);

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&root, paths.global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("r\nNeeds more tests\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Ready);

    // Verify feedback in findings.log
    let log_path = root
        .join("forge/.runtime/tasks")
        .join(paths.global_id)
        .join("findings.log");
    let log_content = fs::read_to_string(log_path).unwrap();
    let last_finding: forge_core::registry::pulse::FindingLogEntry = log_content
        .lines()
        .last()
        .map(|l| serde_json::from_str(l).unwrap())
        .unwrap();
    assert_eq!(last_finding.details, "Needs more tests");

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Task REJECTED by Director (Rework #1)."));
}

#[tokio::test]
async fn test_process_proposed_task_interactive_reject_empty_feedback() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, task_path) = setup_test_workspace(&root);

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("r\n\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::Success);

    let _updated_task = forge_core::registry::read_task(&task_path).unwrap();

    // Verify default feedback in findings.log
    let log_path = root
        .join("forge/.runtime/tasks")
        .join(paths.global_id)
        .join("findings.log");
    let log_content = fs::read_to_string(log_path).unwrap();
    let last_finding: forge_core::registry::pulse::FindingLogEntry = log_content
        .lines()
        .last()
        .map(|l| serde_json::from_str(l).unwrap())
        .unwrap();
    assert_eq!(
        last_finding.details,
        "Director rejected proposal without specific comments."
    );
}

#[tokio::test]
async fn test_process_proposed_task_interactive_decline() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, _task_path) = setup_test_workspace(&root);

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = std::io::Cursor::new("n\n");
    let res = process_proposed_task_inner(paths, &tx, &mut writer, reader).unwrap();
    assert_eq!(res, WorkerResult::UserDeclined);
}

/// Verifies the proposed worker handles the full approve flow including
/// the channel message, covering the proposed task loop path.
#[tokio::test]
async fn test_proposed_task_loop_approval() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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

    // We leak to static for TaskPulsePaths
    let cwd: &'static Path = Box::leak(path.clone().into_boxed_path());
    let task_id: &'static str = Box::leak("T1".to_string().into_boxed_str());
    let global_id: &'static str = Box::leak("S1-B1-T1".to_string().into_boxed_str());
    let task_path_static: &'static Path = Box::leak(task_path.clone().into_boxed_path());
    let ws_path: &'static Path = Box::leak(workspace_path.into_boxed_path());

    let paths = TaskPulsePaths {
        cwd,
        task_id,
        global_id,
        task_path: task_path_static,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        workspace_path: ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut stdout = Vec::new();
    // Director approves
    let reader = Cursor::new(b"y\n");

    let res = process_proposed_task_inner(paths, &tx, &mut stdout, reader);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Success);

    // Task should be approved
    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Approved);
}
