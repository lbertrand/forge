use crate::commands::work::worker::{
    process_ready_task, process_review_task, spawn_agent, sync_status_from_workspace,
};
use forge_core::registry::{Finding, Task, TaskPulse, TaskStatus};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_process_review_task_basic() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    let b_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path, tx).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }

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
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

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
async fn test_logical_impossibility_dead_letter_review() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }

    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup Registry Task
    let b_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // 2. Setup Agent Asset
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("chief.md"), "# Chief Agent").unwrap();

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
    ws_task.findings.push(Finding {
        agent: "test-agent".to_string(),
        timestamp_secs: 0,
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
        details: "test".to_string(),
        data: None,
    });
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path.clone(), tx).await;
    assert!(res.is_ok(), "process_review_task failed: {:?}", res.err());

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
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path, tx).await;
    assert!(res.is_ok());
}

#[test]
fn test_sync_status_from_workspace() {
    {
        let _guard = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    let reg = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(ws.join("forge/registry/blueprints/B1/tasks")).unwrap();
    fs::create_dir_all(&reg).unwrap();

    let task_path = reg.join("T1.json");
    let ws_task_path = ws.join("forge/registry/blueprints/B1/tasks/T1.json");

    let mut task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    task.status = TaskStatus::Completed;
    fs::write(&ws_task_path, serde_json::to_string(&task).unwrap()).unwrap();

    sync_status_from_workspace(root, &ws, &task_path).unwrap();

    let synced: Task = serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_spawn_agent_binary_not_found() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let agent_dir = root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST").unwrap();

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/binary");
    }

    let res = spawn_agent(root, &ws, "T1", "test", None, None, false).await;
    assert!(res.is_err());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_exit_failure() {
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
        fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@exit 1").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let res = spawn_agent(root, &ws, "T1", "test", None, None, false).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("exited with status"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_timeout() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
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
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@timeout /t 10").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "1");
    }

    let res = spawn_agent(root, &ws, "T1", "test", None, None, false).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_spawn_agent_silence_timeout() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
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
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@timeout /t 10").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
    }

    let res = spawn_agent(root, &ws, "T1", "test", None, None, false).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("silence timeout"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_handle_task_error_retry() {
    use crate::commands::work::worker::{TaskPulsePaths, handle_task_error};
    let temp = tempdir().unwrap();
    let root = temp.path();
    let b_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        workspace_path: &root.join("ws"),
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    handle_task_error(
        paths,
        anyhow::anyhow!("test error"),
        &tx,
        "smith",
        TaskStatus::Ready,
    )
    .await
    .unwrap();

    let updated: Task = serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    let pulse = TaskPulse::read(root, "T1").unwrap();
    assert_eq!(pulse.context.unwrap().failure_count, 1);
    assert_eq!(updated.status, TaskStatus::Ready);

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Retrying (Attempt 1/3)"));
}

#[tokio::test]
async fn test_handle_task_error_stuck() {
    use crate::commands::work::worker::{TaskPulsePaths, handle_task_error};
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let root = temp.path();
    let b_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };

    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let pulse = TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            failure_count: 2,
            last_error: Some(forge_core::registry::ErrorContext {
                retry_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(root, "T1").unwrap();

    let ws_path = root.join("ws");
    fs::create_dir_all(&ws_path).unwrap();

    // Setup Planner Asset
    let agent_dir = root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("planner.md"), "# Planner").unwrap();

    // Setup Mock Binary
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
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@exit 0").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        workspace_path: &ws_path,
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    handle_task_error(
        paths,
        anyhow::anyhow!("test error"),
        &tx,
        "smith",
        TaskStatus::Ready,
    )
    .await
    .unwrap();

    let updated: Task = serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    let pulse = TaskPulse::read(root, "T1").unwrap();
    assert_eq!(pulse.context.unwrap().failure_count, 3);
    assert_eq!(updated.status, TaskStatus::Stuck);

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Moving to STUCK"));

    // Check for crisis dashboard
    let dashboard = root.join("forge/.runtime/crisis/T1.md");
    assert!(dashboard.exists());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_log_line_filters() {
    {
        let _guard = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut log_file = fs::File::create(&log_path).unwrap();

    use crate::commands::work::worker::process_log_line;

    // Test normal line
    process_log_line("Hello", &mut log_file, "TAG", "T1");
    // Test empty line
    process_log_line("", &mut log_file, "TAG", "T1");
    // Test YOLO filter
    process_log_line("YOLO MODE", &mut log_file, "TAG", "T1");
    // Test tool filter
    process_log_line("Executing tool", &mut log_file, "TAG", "T1");
    // Test pulse finished filter
    process_log_line("pulse FINISHED", &mut log_file, "TAG", "T1");
    // Test empty parens filter
    process_log_line("do_something()", &mut log_file, "TAG", "T1");

    let content = fs::read_to_string(&log_path).unwrap();
    assert!(content.contains("Hello"));
    assert!(content.contains("YOLO MODE"));
}

#[tokio::test]
async fn test_handle_task_error_read_task_fail() {
    use crate::commands::work::worker::{TaskPulsePaths, handle_task_error};
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_path = root.join("nonexistent.json");
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        workspace_path: &root.join("ws"),
    };

    let res = handle_task_error(
        paths,
        anyhow::anyhow!("original"),
        &tx,
        "smith",
        TaskStatus::Ready,
    )
    .await;
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "original");
}

#[tokio::test]
async fn test_process_ready_task_incomplete_bail() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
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

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }

    // 4. Setup Workspace Task that remains IN_PROGRESS
    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();

    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::InProgress;
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path.clone(), tx).await;
    assert!(res.is_ok()); // The error is caught by process_ready_task and handled via handle_task_error

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);

    let pulse = forge_core::registry::TaskPulse::read(&path, "T1").unwrap();
    assert_eq!(pulse.context.unwrap().failure_count, 1);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_timeout_env() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("smith.md"), "# Smith").unwrap();

    let gemini_path = path.join("gemini");
    #[cfg(unix)]
    {
        fs::write(&gemini_path, "#!/bin/sh\nsleep 10").unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@timeout /t 10").unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "1");
    }

    let res = spawn_agent(&path, &path, "T1", "smith", None, None, false).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
    }
}

#[test]
fn test_sync_status_from_workspace_basic() {
    {
        let _guard = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let ws_path = path.join("ws/forge/registry/blueprints/B1/tasks");
    let reg_path = path.join("reg/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    fs::create_dir_all(&reg_path).unwrap();

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();
    fs::write(
        reg_path.join("T1.json"),
        serde_json::to_string(&Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        })
        .unwrap(),
    )
    .unwrap();

    sync_status_from_workspace(
        &path.join("reg"),
        &path.join("ws"),
        &reg_path.join("T1.json"),
    )
    .unwrap();

    let updated: Task =
        serde_json::from_str(&fs::read_to_string(reg_path.join("T1.json")).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_process_review_task_error() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&reg_dir).unwrap();
    let task_path = reg_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // No gemini mock, so spawn_agent will fail
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path.clone(), tx).await;
    assert!(res.is_ok()); // Error handled via handle_task_error

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    // Should remain in Review or move to Ready if it was a Smith fail,
    // but handle_task_error moves it to its 'failed_status' which is Review for Chief.
    assert_eq!(updated.status, TaskStatus::Review);
}

#[tokio::test]
async fn test_process_review_task_logical_impossibility() {
    {
        let _lock = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&reg_dir).unwrap();

    // Create agent asset
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("chief.md"), "# Chief").unwrap();

    let task_path = reg_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // Setup workspace with logically impossible finding AND update status there
    let ws_root = path.join("forge/.runtime/workspaces/T1");
    let ws_task_dir = ws_root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed; // Definitely pass baton
    ws_task.findings.push(forge_core::registry::Finding {
        agent: "chief".to_string(),
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
        ..Default::default()
    });
    fs::write(
        ws_task_dir.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    // Mock gemini to succeed immediately
    let gemini_path = path.join("gemini_logical_impossibility_mock");
    fs::write(&gemini_path, "#!/bin/sh\nwhile [ $# -gt 0 ]; do shift; done\necho 'activity'\nsleep 1\nexit 0").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "666");
    }
    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let handle = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            println!("{}", msg);
        }
    });

    tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;

    let _ = process_review_task(path.clone(), task, task_path.clone(), tx).await;

    // Give time for final messages to be processed
    tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
    handle.abort();

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[test]
fn test_sync_status_from_workspace_missing_file() {
    {
        let _guard = forge_core::test_utils::SERIAL_TEST.lock().unwrap();
    }
    let temp = tempdir().unwrap();
    let path = temp.path();
    let reg_file = path.join("T1.json");
    // Should return Err if file missing
    assert!(sync_status_from_workspace(path, path, &reg_file).is_err());
}
