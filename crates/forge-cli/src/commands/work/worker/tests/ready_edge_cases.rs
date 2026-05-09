use super::*;
use crate::commands::work::worker::{MockExecutor, process_ready_task_inner};
use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
use tempfile::tempdir;

#[tokio::test]
async fn test_process_ready_task_corrupted_task_file() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    // Write invalid markdown that fails to parse as Task
    fs::write(&task_path, "Invalid Task Content").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    // We pass a dummy Task struct because process_ready_task_inner takes one,
    // but the loop inside will try to re-read it from task_path.
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };

    let res = process_ready_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(
        res.is_ok(),
        "Expected success (graceful handling) even with corrupted task file, but got {:?}",
        res.err()
    );
}

#[tokio::test]
async fn test_process_ready_task_corrupted_pulse_file() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Write invalid JSON to pulse.json
    let runtime_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("pulse.json"), "{ invalid json").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(
        res.is_ok(),
        "Expected success (graceful handling) even with corrupted pulse file, but got {:?}",
        res.err()
    );
}

#[tokio::test]
async fn test_process_ready_task_failure_escalation_to_stuck() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        failure_count: 3,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    let updated = registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Stuck);
}
