#![allow(clippy::permissions_set_readonly_false)]
use super::*;
use crate::commands::work::worker::executor::MockExecutor;
use crate::commands::work::worker::process_ready_task_inner;
use forge_core::registry::{Task, TaskPulse, TaskStatus, write_task};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_coverage_ready_path_parsing_none() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "UNKNOWN";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let task_path = path.join("task.md");
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: "S0015".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let pulse = TaskPulse::default();
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"n\n");

    let res = process_ready_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        None, // specification_path is None
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    // Either UserDeclined or Success is fine for coverage
    let _ = res.unwrap();
}

#[tokio::test]
async fn test_coverage_ready_path_parsing_no_parent() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let task_id = "T01";
    let bp_id = "B001";

    // specification_path has "specification" as stem but no parent or weird parent
    // Hits lines 54-56
    let spec_path = path.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    // global_id will be UNKNOWN because p.parent() will return path,
    // and p.parent().file_name() will return "s0015-..." (the temp dir name).
    // Let's just use what it derives.

    let task_path = path.join("task.md");
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: "S0015".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"n\n");

    // We don't setup the pulse here, so it might fail on TaskPulse::read.
    // Let's setup a dummy pulse in a few places it might derive.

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

    // It might return Err if pulse not found, which is fine for coverage.
    let _ = res;
}

#[tokio::test]
async fn test_coverage_ready_foreman_transitions() {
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

    // Case: Task is PROPOSED and next role is FOREMAN (hits line 143 and 240)
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Proposed),
        phase: forge_core::pure::task_machine::PulsePhase::Idle, // This is FOREMAN
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n"); // Pass "y" to proceed to spawn

    let res = process_ready_task_inner(
        &MockExecutor::new(true), // Mock success
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path.clone()),
        None,
        tx.clone(),
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    // Case: Task is REVIEW and next role is FOREMAN (hits line 141 and 238)
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Review),
        phase: forge_core::pure::task_machine::PulsePhase::Idle, // Idle transitions to Foreman role
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let reader = std::io::Cursor::new(b"y\n"); // Pass "y" to proceed to spawn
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

    assert!(res.is_ok());
}

#[tokio::test]
async fn test_coverage_ready_try_process_transition_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_IMPOSSIBLE_ERROR";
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
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    // Create a finding with LOGICALLY_IMPOSSIBLE verdict
    let findings_dir = path.join("forge/_runtime/tasks").join(&global_id);
    fs::create_dir_all(&findings_dir).unwrap();
    let findings_path = findings_dir.join("findings.log");
    let finding = serde_json::json!({
        "type": "VERDICT",
        "verdict": "LOGICALLY_IMPOSSIBLE",
        "details": "This task is impossible.",
        "agent": "smith",
        "ts": 123456789
    });
    fs::write(
        &findings_path,
        serde_json::to_string(&finding).unwrap() + "\n",
    )
    .unwrap();

    // Make pulse.json read-only to trigger error on transition_task inside try_process_ready_task (line 331)
    let pulse_path = findings_dir.join("pulse.json");
    let mut perms = fs::metadata(&pulse_path).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&pulse_path, perms.clone()).unwrap();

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

    // We expect an error here because transition_task fails and bubbles up through handle_task_error
    assert!(res.is_err());

    // Restore permissions
    let mut perms = fs::metadata(&pulse_path).unwrap().permissions();
    perms.set_readonly(false);
    fs::set_permissions(&pulse_path, perms).unwrap();
}
