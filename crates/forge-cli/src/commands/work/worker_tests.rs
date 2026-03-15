use crate::commands::work::worker::{
    TaskPulsePaths, handle_task_error, process_ready_task, process_review_task, spawn_agent,
    sync_status_from_workspace,
};
use forge_core::registry::{ErrorContext, Finding, PulseContext, Task, TaskPulse, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn setup_mock_gemini(path: &Path) -> PathBuf {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Mock that handles any args and succeeds
        fs::write(
            &gemini_path,
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do shift; done\necho 'activity'\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@echo activity\n@exit 0").unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }
    gemini_path
}

fn setup_furnace_lock(path: &Path) {
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();
}

fn setup_agent_assets(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    let agent_md = "# AGENT: TEST\nContext: ${FORGE_TASK_ID}";
    fs::write(agent_dir.join("smith.md"), agent_md).unwrap();
    fs::write(agent_dir.join("chief.md"), agent_md).unwrap();
    fs::write(agent_dir.join("inspector.md"), agent_md).unwrap();
    fs::write(agent_dir.join("planner.md"), agent_md).unwrap();
}

fn setup_git_repo(path: &Path) {
    use std::process::Command;
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "init").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "initial commit"])
        .output()
        .unwrap();
}

#[tokio::test]
async fn test_process_review_task_basic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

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

    // Mock workspace change
    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path, tx, 50, false).await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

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

    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    ws_task.findings.push(Finding {
        agent: "test".to_string(),
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
        ..Default::default()
    });
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path.clone(), tx, 50, false).await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_mock() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();

    setup_mock_gemini(path);
    setup_agent_assets(path);

    let ws = path.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(path, &ws, "T1", "smith", None, None, false).await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_basic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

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

    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path, tx, 50, false).await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_binary_not_found() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/path");
    }

    let res = spawn_agent(root, &ws, "T1", "test", None, None, false).await;
    assert!(res.is_err());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_agent_assets(root);

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_timeout");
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

    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(root, &ws, "T1", "smith", None, None, false).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("hard timed out"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_handle_task_error_retry() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let b_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        workspace_path: &ws,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let res = handle_task_error(
        paths,
        anyhow::anyhow!("test"),
        &tx,
        "smith",
        TaskStatus::Ready,
    )
    .await;
    assert!(res.is_ok());

    let msg = rx.recv().await.unwrap();
    assert!(msg.contains("Retrying (Attempt 1/3)"));
}

#[tokio::test]
async fn test_process_log_line_filters() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut log_file = fs::File::create(&log_path).unwrap();

    use crate::commands::work::worker::process_log_line;
    process_log_line("normal line", &mut log_file, "AGENT", "T1");
    process_log_line("executing tool", &mut log_file, "AGENT", "T1");

    log_file.sync_all().unwrap(); // Flush to disk

    let content = fs::read_to_string(log_path).unwrap();
    // The log file SHOULD contain everything. Filtering is for stdout.
    assert!(content.contains("normal line"));
    assert!(content.contains("executing tool"));
}

#[tokio::test]
async fn test_process_review_task_logical_impossibility() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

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

    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    let mut ws_task = task.clone();
    ws_task.findings.push(Finding {
        agent: "test".to_string(),
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
        ..Default::default()
    });
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path.clone(), tx, 50, false).await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_sync_status_from_workspace() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    let reg = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(ws.join("forge/registry/blueprints/B1/tasks")).unwrap();
    fs::create_dir_all(&reg).unwrap();

    let task_path = reg.join("T1.json");
    let mut task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    task.status = TaskStatus::Completed;
    fs::write(
        ws.join("forge/registry/blueprints/B1/tasks/T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let res = sync_status_from_workspace(root, &ws, &task_path);
    assert!(res.is_ok());

    let synced: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter_review() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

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

    let ws_path = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    let mut ws_task = task.clone();
    ws_task.findings.push(Finding {
        agent: "test".to_string(),
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
        ..Default::default()
    });
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path.clone(), tx, 50, false).await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_exit_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let agent_dir = root.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("test.md"), "# TEST").unwrap();

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_fail");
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
async fn test_spawn_agent_silence_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    setup_agent_assets(root);

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini_silence");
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

    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(root, &ws, "T1", "smith", None, None, false).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("silence timeout"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_handle_task_error_stuck() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let b_dir = root.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws = root.join("ws");
    fs::create_dir_all(&ws).unwrap();

    // Setup for planner spawn on stuck
    setup_agent_assets(root);
    setup_mock_gemini(root);

    let mut pulse = TaskPulse::default();
    let context = PulseContext {
        last_error: Some(ErrorContext {
            retry_count: 2,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, "T1").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        workspace_path: &ws,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = handle_task_error(
        paths,
        anyhow::anyhow!("test"),
        &tx,
        "smith",
        TaskStatus::Ready,
    )
    .await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Stuck);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_handle_task_error_read_task_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_path = root.join("nonexistent.json");
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let ws = root.join("ws");

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        workspace_path: &ws,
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
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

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

    // Setup Workspace Task that remains READY (baton not passed)
    let ws_task_dir = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    unsafe {
        std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "666");
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(path.clone(), task, task_path, tx, 50, false).await;
    assert!(res.is_ok());

    let mut found_bail = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("baton was not passed") {
            found_bail = true;
        }
    }
    assert!(
        found_bail,
        "Did not find 'baton was not passed' error in pulse messages"
    );

    unsafe {
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_spawn_agent_timeout_env() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_agent_assets(&path);
    let _gemini_path = setup_mock_gemini(&path);

    unsafe {
        std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "10");
    }

    let ws = path.join("ws");
    fs::create_dir_all(&ws).unwrap();

    let res = spawn_agent(&path, &ws, "T1", "smith", None, None, false).await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
    }
}

#[tokio::test]
async fn test_sync_status_from_workspace_basic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let ws_path = path.join("ws/forge/registry/blueprints/B1/tasks");
    let reg_path = path.join("reg/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_path).unwrap();
    fs::create_dir_all(&reg_path).unwrap();

    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let reg_file = reg_path.join("T1.json");
    fs::write(&reg_file, serde_json::to_string(&task).unwrap()).unwrap();

    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_path.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let res = sync_status_from_workspace(&path.join("reg"), &path.join("ws"), &reg_file);
    assert!(res.is_ok());

    let synced: Task = serde_json::from_str(&fs::read_to_string(reg_file).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_process_review_task_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);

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

    // Set a non-existent binary to ensure immediate failure
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/binary");
    }

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(path.clone(), task, task_path.clone(), tx, 50, false).await;

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }

    assert!(res.is_ok()); // Error handled via handle_task_error

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Review);
}

#[tokio::test]
async fn test_sync_status_from_workspace_missing_file() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();
    let reg_file = path.join("T1.json");
    // Should return Err if file missing
    assert!(sync_status_from_workspace(path, path, &reg_file).is_err());
}
