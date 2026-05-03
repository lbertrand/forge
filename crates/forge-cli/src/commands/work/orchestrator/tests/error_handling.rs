use super::{setup_furnace_lock, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use forge_core::registry::{Task, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_no_manifest() {
    let temp = tempdir().unwrap();
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let res =
        run_with_writer_inner(temp.path().to_path_buf(), &mut buffer, reader, shutdown_rx).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Manifest not found"));
}

#[tokio::test]
async fn test_orchestrator_dead_letter() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_furnace_lock(&path);

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Pending, // Must be Pending for write_task
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    write_task(&task_path, &task, None).unwrap();

    // Set status to DeadLetter via pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::DeadLetter).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mock_gemini = path.join("mock_gemini.sh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(
            &mock_gemini,
            "#!/bin/sh\necho \"Planner starting...\"\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&mock_gemini).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&mock_gemini, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &mock_gemini);
    }

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let _ = run_with_writer_inner(path.to_path_buf(), &mut buffer, reader, shutdown_rx).await;

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Logical impossibility detected"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_handles_task_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    crate::commands::work::tests::setup_mock_gemini(&path, 1);

    // Git repo required for workspace provisioning
    use std::process::Command;
    Command::new("git")
        .arg("init")
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "Test"])
        .current_dir(&path)
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git")
        .args(["add", "."])
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "init"])
        .current_dir(&path)
        .output()
        .unwrap();

    // Mock task that will fail (mock gemini set to exit 1)
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    write_task(&task_path, &task, None).unwrap();

    Command::new("git")
        .args(["add", "."])
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "add task"])
        .current_dir(&path)
        .output()
        .unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");
    let result = run_with_writer_inner(path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok()); // Error handled per-task

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_dead_letter_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    crate::commands::work::tests::setup_mock_gemini(&path, 0);

    // Create a DEAD-LETTER task
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Pending, // Must be Pending for write_task
        ..Default::default()
    };
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T01.md");
    write_task(&task_path, &task, None).unwrap();

    // Set status to DeadLetter via pulse
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext::default();
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::DeadLetter).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    // Should return Ok and stop loop
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");
    let result = run_with_writer_inner(path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Logical impossibility detected"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
