use super::*;
use forge_core::registry::{AgentRole, Finding, PulseContext, TaskPulse};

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
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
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
    let res = process_ready_task(
        path.clone(),
        task,
        task_path.clone(),
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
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
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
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
async fn test_process_ready_task_max_agents() {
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

    // Pulse with baton back to SMITH to allow loop
    let pulse = TaskPulse {
        context: Some(PulseContext {
            assigned_role: Some(AgentRole::Smith),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "T1").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        1, // max 1 agent
        false,
    )
    .await;

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_no_assigned_role_break() {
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

    // Pulse with NO assigned role
    let pulse = TaskPulse {
        context: Some(PulseContext {
            assigned_role: None,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "T1").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_escalation() {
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

    // Pulse with high failure count
    let pulse = TaskPulse {
        context: Some(PulseContext {
            failure_count: 3,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "T1").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let _ = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        1,
        false,
    )
    .await;

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_incomplete_in_progress() {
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

    // Workspace Task that remains IN_PROGRESS
    let ws_task_dir = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::InProgress;
    fs::write(
        ws_task_dir.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let _ = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        1,
        false,
    )
    .await;

    let mut found_bail = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Task remained IN_PROGRESS") {
            found_bail = true;
        }
    }
    assert!(found_bail);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_baton_pass() {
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

    // Pulse with baton passed to FOREMAN
    let ws_pulse_dir = path.join("forge/.runtime/workspaces/T1/forge/.runtime/pulses");
    fs::create_dir_all(&ws_pulse_dir).unwrap();
    let ws_pulse = TaskPulse {
        context: Some(PulseContext {
            assigned_role: Some(AgentRole::Foreman),
            ..Default::default()
        }),
        ..Default::default()
    };
    ws_pulse
        .write(&path.join("forge/.runtime/workspaces/T1"), "T1")
        .unwrap();

    let ws_task_dir = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::InProgress;
    fs::write(
        ws_task_dir.join("T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_roles() {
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

    for role in [AgentRole::Auditor, AgentRole::Foreman, AgentRole::Analyst] {
        let pulse = TaskPulse {
            context: Some(PulseContext {
                assigned_role: Some(role),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "T1").unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = process_ready_task(
            path.clone(),
            task.clone(),
            task_path.clone(),
            path.join("forge/registry/blueprints/B1/manifest.json"),
            tx,
            1,
            false,
        )
        .await;
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_reports_spawner_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);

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

    // Set non-existent binary to trigger try_process_ready_task error
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/binary");
    }

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok()); // Should return Ok because error is handled by handle_task_error

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_handles_sync_failure() {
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

    // Remove workspace task file after spawn to trigger sync failure
    // (We need to wait for spawn... but try_process_ready_task is sequential)

    // Actually, sync_status_from_workspace fails if ws_task_path doesn't exist.
    // try_process_ready_task calls spawn_agent then sync_status_from_workspace.

    // Let's just mock a case where sync_status_from_workspace returns Err.
    // The easiest way is to NOT create the workspace task file.

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_max_agents_yield() {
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

    // Mock pulse that wants to continue
    let pulse = TaskPulse {
        context: Some(PulseContext {
            assigned_role: Some(AgentRole::Smith),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "T1").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let _ = process_ready_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        0, // Set max agents to 0 to trigger immediate yield
        false,
    )
    .await;

    let mut found_yield = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Max agent threshold reached") {
            found_yield = true;
        }
    }
    assert!(found_yield);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_planner_chief() {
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

    for role in [AgentRole::Planner, AgentRole::Chief] {
        let pulse = TaskPulse {
            context: Some(PulseContext {
                assigned_role: Some(role),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "T1").unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = process_ready_task(
            path.clone(),
            task.clone(),
            task_path.clone(),
            path.join("forge/registry/blueprints/B1/manifest.json"),
            tx,
            1,
            false,
        )
        .await;
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
