use super::*;
use crate::commands::work::worker::TaskPulsePaths;
use crate::commands::work::worker::proposed::process_proposed_task_inner;
use forge_core::registry::{Finding, Task, TaskPulse, TaskStatus, write_task};
use std::collections::BTreeMap;
use std::fs;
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
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    });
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
async fn test_process_proposed_task_non_interactive() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, _task_path) = setup_test_workspace(&root);

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    // non-interactive
    let mut writer = Vec::new();
    let reader = std::iter::empty::<String>();
    let res = process_proposed_task_inner(paths, &tx, false, &mut writer, reader).await;
    assert!(res.is_ok());

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Task is PROPOSED. Awaiting Director approval."));
}

#[tokio::test]
async fn test_process_proposed_task_interactive_approve() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, task_path) = setup_test_workspace(&root);

    let mut pulse = TaskPulse {
        review: Some(forge_core::registry::ReviewPackage {
            summary: "Looks good".to_string(),
            quality_gates: BTreeMap::new(),
            traceability: BTreeMap::new(),
            verdict: "PASS".to_string(),
        }),
        ..Default::default()
    };
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    });
    pulse.write(&root, paths.global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = vec!["y".to_string()].into_iter();
    let res = process_proposed_task_inner(paths, &tx, true, &mut writer, reader).await;
    assert!(res.is_ok());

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
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    });
    pulse.findings.push(Finding {
        agent: "inspector".to_string(),
        timestamp_secs: 0,
        verdict: "ERROR".to_string(),
        details: "failed".to_string(),
        data: None,
    });
    pulse.write(&root, paths.global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = vec!["n".to_string(), "Needs more tests".to_string()].into_iter();
    let res = process_proposed_task_inner(paths, &tx, true, &mut writer, reader).await;
    assert!(res.is_ok());

    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Ready);
    assert_eq!(
        updated_task.findings.last().unwrap().details,
        "Needs more tests"
    );

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Task REJECTED by Director."));
}

#[tokio::test]
async fn test_process_proposed_task_interactive_reject_empty_feedback() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let (paths, _task, task_path) = setup_test_workspace(&root);

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let mut writer = Vec::new();
    let reader = vec!["n".to_string(), "".to_string()].into_iter();
    let res = process_proposed_task_inner(paths, &tx, true, &mut writer, reader).await;
    assert!(res.is_ok());

    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(
        updated_task.findings.last().unwrap().details,
        "Director rejected proposal without specific comments."
    );
}
