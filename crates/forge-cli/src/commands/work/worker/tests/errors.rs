use super::*;
use crate::commands::work::worker::{TaskPulsePaths, handle_task_error};
use forge_core::registry::{Task, TaskPulse, TaskStatus};
use tempfile::tempdir;

#[tokio::test]
async fn test_handle_task_error_basic() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: Some(&root.join("blueprint.md")),
        specification_path: Some(&root.join("specification.md")),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res: anyhow::Result<()> = handle_task_error(
        paths,
        anyhow::anyhow!("test"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
}

#[tokio::test]
async fn test_handle_task_error_dead_letter() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();

    setup_mock_gemini(root, 0);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::PulseContext {
        failure_count: 4,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: Some(&root.join("blueprint.md")),
        specification_path: Some(&root.join("specification.md")),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res: anyhow::Result<()> = handle_task_error(
        paths,
        anyhow::anyhow!("test"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);
}
