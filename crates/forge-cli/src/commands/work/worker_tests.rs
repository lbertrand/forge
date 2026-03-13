use crate::commands::work::worker::{process_ready_task, process_review_task, sync_status_from_workspace, spawn_agent};
use forge_core::registry::{Task, TaskStatus, Finding};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_process_review_task_basic() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let b_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task { id: "T1".to_string(), blueprint: "B1".to_string(), status: TaskStatus::Review, ..Default::default() };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path, tx).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter() {
    let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();

    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    
    // 1. Setup Registry Task
    let b_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task { 
        id: "T1".to_string(), 
        blueprint: "B1".to_string(), 
        status: TaskStatus::Ready, 
        ..Default::default() 
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // 2. Setup Agent Asset
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("smith.md"), "# Smith Agent").unwrap();

    // 3. Setup Mock Binary
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@exit 0").unwrap();
    }
    
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    // 4. Setup Workspace Task with LOGICALLY_IMPOSSIBLE finding
    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed; // Move it out of Ready to pass the "baton passed" check
    ws_task.findings.push(Finding { 
        agent: "test-agent".to_string(),
        timestamp_secs: 0,
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(), 
        details: "test".to_string(),
        data: None,
    });
    fs::write(ws_path.join("T1.json"), serde_json::to_string(&ws_task).unwrap()).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path.clone(), tx).await;
    assert!(res.is_ok(), "process_ready_task failed: {:?}", res.err());
    
    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_mock() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();
    
    let agent_dir = root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST").unwrap();

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = spawn_agent(root, &ws, "T1", "test", None, None, false).await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_basic() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let b_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task { id: "T1".to_string(), blueprint: "B1".to_string(), status: TaskStatus::Ready, ..Default::default() };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path, tx).await;
    assert!(res.is_ok());
}

#[test]
fn test_sync_status_from_workspace() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    let reg = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws.join("forge/registry/blueprints/B1/tasks")).unwrap();
    fs::create_dir_all(&reg).unwrap();

    let task_path = reg.join("T1.json");
    let ws_task_path = ws.join("forge/registry/blueprints/B1/tasks/T1.json");

    let mut task = Task { id: "T1".to_string(), status: TaskStatus::Ready, ..Default::default() };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();
    
    task.status = TaskStatus::Completed;
    fs::write(&ws_task_path, serde_json::to_string(&task).unwrap()).unwrap();

    sync_status_from_workspace(root, &ws, &task_path).unwrap();
    
    let synced: Task = serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
}
