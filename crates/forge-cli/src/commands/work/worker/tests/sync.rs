use crate::commands::work::worker::sync_status_from_workspace;
use forge_core::registry::{Finding, Task, TaskPulse, TaskStatus};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_sync_status_from_workspace_basic() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let reg_task_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&reg_task_dir).unwrap();
    let task_path = reg_task_dir.join(format!("{}.json", task_id));

    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_task_dir = ws.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    sync_status_from_workspace(root, &ws, &task_path, &global_id, &task).unwrap();

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Completed);
}

#[test]
fn test_sync_status_promotes_findings() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let reg_task_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&reg_task_dir).unwrap();
    let task_path = reg_task_dir.join(format!("{}.json", task_id));
    let task = Task::default();
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // Pulse with findings in central repo (S0012)
    let pulse_dir = root.join("forge/.runtime/tasks").join(&global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let mut pulse = TaskPulse::default();
    pulse.findings.push(Finding {
        agent: "smith".to_string(),
        verdict: "SUCCESS".to_string(),
        ..Default::default()
    });
    pulse.write(root, &global_id).unwrap();

    // Mock workspace task file
    let ws_task_dir = ws.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    sync_status_from_workspace(root, &ws, &task_path, &global_id, &task).unwrap();

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.findings.len(), 1);
    assert_eq!(updated.findings[0].agent, "smith");
}
