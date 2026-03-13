use crate::commands::work::crisis::generate_crisis_dashboard;
use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{self, Task, TaskStatus};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn setup_test_agents(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();

    let agent_md = "# AGENT: TEST\nContext: ${FORGE_TASK_ID}";
    fs::write(agent_dir.join("foreman.md"), agent_md).unwrap();
    fs::write(agent_dir.join("smith.md"), agent_md).unwrap();
    fs::write(agent_dir.join("inspector.md"), agent_md).unwrap();
    fs::write(agent_dir.join("auditor.md"), agent_md).unwrap();
    fs::write(agent_dir.join("chief.md"), agent_md).unwrap();
    fs::write(agent_dir.join("planner.md"), agent_md).unwrap();

    setup_mock_gemini(path, 0);
}

pub fn setup_mock_gemini(path: &Path, exit_code: i32) -> PathBuf {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, format!("#!/bin/sh\nexit {}", exit_code)).unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }
    gemini_path
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_governor_processes_ready_task() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_agents(&path);

    Command::new("git")
        .arg("init")
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "init"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    let b_dir = reg_dir.join("blueprints/B0001");
    fs::create_dir_all(b_dir.join("tasks")).unwrap();
    fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

    let task_id = "B0001-T01";
    let task = Task {
        id: task_id.to_string(),
        blueprint: "B0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b_dir.join("tasks/B0001-T01.json"), &task).unwrap();

    let mut buffer: Vec<u8> = Vec::new();
    let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
    assert!(result.is_ok());

    let updated_task = registry::read_task(&b_dir.join("tasks/B0001-T01.json")).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Ready);
    assert!(
        path.join("forge/.runtime/workspaces")
            .join(task_id)
            .exists()
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn test_governor_stuck_after_three_failures() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_agents(&path);

    Command::new("git")
        .arg("init")
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.email", "t@e.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["config", "user.name", "t"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "i"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    let b_dir = reg_dir.join("blueprints/B0001");
    fs::create_dir_all(b_dir.join("tasks")).unwrap();
    fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

    let task_id = "B0001-T01";
    let task = Task {
        id: task_id.to_string(),
        blueprint: "B0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_path = b_dir.join("tasks/B0001-T01.json");
    registry::write_task(&task_path, &task).unwrap();

    setup_mock_gemini(&path, 1);

    let mut buffer: Vec<u8> = Vec::new();
    let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
    let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
    let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

    let final_task = registry::read_task(&task_path).unwrap();
    assert_eq!(final_task.status, TaskStatus::Stuck);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[test]
fn test_generate_crisis_dashboard() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let ws_path = path.join("ws");
    fs::create_dir_all(&ws_path).unwrap();

    let task = Task {
        id: "T1".to_string(),
        title: "Test Task".to_string(),
        ..Default::default()
    };

    let result = generate_crisis_dashboard(&path, &ws_path, &task);
    assert!(result.is_ok());
    let dashboard_path = result.unwrap();
    assert!(dashboard_path.exists());
    let content = fs::read_to_string(dashboard_path).unwrap();
    assert!(content.contains("CRISIS DASHBOARD"));
    assert!(content.contains("Test Task"));
}
