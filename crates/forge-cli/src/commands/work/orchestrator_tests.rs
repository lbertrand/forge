use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{self, Task, TaskStatus};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[tokio::test]
async fn test_governor_promotes_tasks() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    
    let reg_dir = path.join("forge/registry");
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[]}"#).unwrap();

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Pending,
        depends_on: vec![], // No dependencies means it should be promoted
        ..Default::default()
    };
    let task_path = b_dir.join("T1.json");
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let mut buffer: Vec<u8> = Vec::new();
    let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
    
    let updated: Task = serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
    assert!(String::from_utf8_lossy(&buffer).contains("Promoted 1 tasks to READY"));
}

#[tokio::test]
async fn test_governor_idle_when_no_tasks() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[]}"#).unwrap();

    let mut buffer: Vec<u8> = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, Some(1), false).await;
    assert!(result.is_ok());
    assert!(String::from_utf8_lossy(&buffer).contains("Facility IDLE"));
}
