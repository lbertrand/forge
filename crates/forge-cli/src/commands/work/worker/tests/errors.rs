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
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, serde_json::to_string(&task_for_disk).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::InProgress).unwrap(),
    );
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

    let updated = forge_core::registry::read_task(&task_path).unwrap();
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
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, serde_json::to_string(&task_for_disk).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::InProgress).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    let mut pulse = TaskPulse::default();
    let mut context = forge_core::registry::PulseContext {
        failure_count: 2,
        ..Default::default()
    };
    context.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::InProgress).unwrap());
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

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Stuck);
}

#[tokio::test]
async fn test_handle_task_error_transient_does_not_increment_failure_count() {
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
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, serde_json::to_string(&task_for_disk).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::InProgress).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    // Set failure_count to 4 — one more real failure would trigger DEAD-LETTER
    let mut pulse = TaskPulse::default();
    let mut context = forge_core::registry::PulseContext {
        failure_count: 4,
        ..Default::default()
    };
    context.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::InProgress).unwrap());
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

    // Zero backoff for test speed
    unsafe {
        std::env::set_var("FORGE_TRANSIENT_BACKOFF_SECS", "0");
    }

    // Transient rate limit error — should NOT increment failure_count or move to DEAD-LETTER
    let res: anyhow::Result<()> = handle_task_error(
        paths,
        anyhow::anyhow!("rate limit exceeded: 429 Too Many Requests"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    unsafe {
        std::env::remove_var("FORGE_TRANSIENT_BACKOFF_SECS");
    }

    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("API limit or transient error reached"));

    // Task status should be unchanged (still InProgress) — transient error, no status change
    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::InProgress);

    // failure_count should still be 4 — not incremented
    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    assert_eq!(updated_pulse.context.unwrap().failure_count, 4);
}

#[tokio::test]
async fn test_handle_task_error_silence_timeout_is_transient() {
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
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, serde_json::to_string(&task_for_disk).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::InProgress).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    // Write initial pulse so it can be read back
    let pulse = TaskPulse::default();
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

    unsafe {
        std::env::set_var("FORGE_TRANSIENT_BACKOFF_SECS", "0");
    }

    let res: anyhow::Result<()> = handle_task_error(
        paths,
        anyhow::anyhow!("SMITH pulse failed: silence timeout (1200s) exceeded"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    unsafe {
        std::env::remove_var("FORGE_TRANSIENT_BACKOFF_SECS");
    }

    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("API limit or transient error reached"));

    // failure_count should be 0 — silence timeout is transient
    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    let failure_count = updated_pulse.context.map(|c| c.failure_count).unwrap_or(0);
    assert_eq!(failure_count, 0);
}
