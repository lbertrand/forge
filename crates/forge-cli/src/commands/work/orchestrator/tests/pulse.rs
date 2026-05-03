use super::setup_test_hierarchy;
use crate::commands::work::orchestrator::run_with_writer_inner;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry::{Task, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::process::Command;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_pulse_cycle() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    crate::commands::work::tests::setup_mock_gemini(&path, 0);

    // Git repo required for workspace provisioning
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

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    write_task(&task_path, &task, None).unwrap();

    // Commit the task file so it exists in the worktree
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
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let result = run_with_writer_inner(path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok(), "run_with_writer failed: {:?}", result.err());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
