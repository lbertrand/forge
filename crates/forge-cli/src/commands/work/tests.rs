use crate::commands::work::crisis::generate_crisis_dashboard;
use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{self, Task, TaskStatus};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

use forge_core::test_utils::SERIAL_TEST;

pub fn setup_test_agents(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();

    // Create furnace lock so auto-launch returns immediately in tests
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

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
async fn test_governor_pulse_integration() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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

    let task = Task {
        id: "B0001-T01".to_string(),
        blueprint: "B0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b_dir.join("tasks/B0001-T01.json"), &task).unwrap();

    let mut buffer: Vec<u8> = Vec::new();
    let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), 50, false, 100).await;
    assert!(result.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_generate_crisis_dashboard_minimal() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let ws_path = path.join("ws");
    fs::create_dir_all(&ws_path).unwrap();

    let task = Task {
        id: "T1".to_string(),
        title: "Test Task".to_string(),
        ..Default::default()
    };

    let pulse = registry::TaskPulse {
        context: Some(registry::PulseContext {
            failure_count: 5,
            last_error: Some(registry::ErrorContext {
                agent: "smith".to_string(),
                message: "compilation error".to_string(),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    // Setup git in workspace to test git status branch
    Command::new("git")
        .arg("init")
        .current_dir(&ws_path)
        .output()
        .unwrap();
    fs::write(ws_path.join("dirty.txt"), "dirty").unwrap();

    let result = generate_crisis_dashboard(&path, &ws_path, &task, &pulse);
    assert!(result.is_ok());
    let dashboard_path = result.unwrap();
    assert!(dashboard_path.exists());
    let content = fs::read_to_string(dashboard_path).unwrap();
    assert!(content.contains("TASK T1"));
    assert!(content.contains("5 failures"));
    assert!(content.contains("Test Task"));
    assert!(content.contains("dirty.txt"));
    assert!(content.contains("compilation error"));
}
