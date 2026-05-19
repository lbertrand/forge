use super::setup_test_hierarchy;
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{Task, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_dead_letter_user_declined() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    // Create a DEAD-LETTER task on disk
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T01.md");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::DeadLetter,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set status to DeadLetter in manifest (to be consistent)
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Also set status to DeadLetter via pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::DeadLetter).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"n\n"); // User declines
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("User declined escalation"));
}

#[tokio::test]
async fn test_orchestrator_stuck_user_declined() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    // Create a STUCK task on disk
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T01.md");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Stuck,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set status to Stuck in manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Stuck;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Also set status to Stuck via pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Stuck).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"n\n"); // User declines
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("User declined escalation"));
}

#[tokio::test]
async fn test_orchestrator_dead_letter_eof() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T01.md");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::DeadLetter,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set status to DeadLetter in manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::DeadLetter).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b""); // EOF
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_orchestrator_stuck_eof() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T01.md");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Stuck,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set status to Stuck in manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Stuck;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Stuck).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b""); // EOF
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}
