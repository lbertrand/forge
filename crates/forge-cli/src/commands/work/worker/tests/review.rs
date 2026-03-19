use super::*;
use forge_core::registry::{AgentRole, Checkpoint, Finding, Lease, Lesson, PulseContext, ReviewPackage, TaskPulse};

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
    let res = process_review_task(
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
    let res = process_review_task(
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
    let res = process_review_task(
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
    let res = process_review_task(
        path.clone(),
        task,
        task_path.clone(),
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    )
    .await;

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }

    assert!(res.is_ok()); // Error handled via handle_task_error

    let updated: Task = serde_json::from_str(&fs::read_to_string(task_path).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Review);
}

#[tokio::test]
async fn test_process_review_task_max_agents() {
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

    // Pulse with baton back to AUDITOR to allow loop
    let mut pulse = TaskPulse::default();
    pulse.context = Some(PulseContext {
        assigned_role: Some(AgentRole::Auditor),
        ..Default::default()
    });
    pulse.write(&path, "T1").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        1, // max 1 agent
        false,
    ).await;
    
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_incomplete_review() {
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

    // Setup Workspace Task that remains in REVIEW (baton not passed)
    let ws_task_dir = path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let _ = process_review_task(
        path.clone(),
        task,
        task_path,
        path.join("forge/registry/blueprints/B1/manifest.json"),
        tx,
        50,
        false,
    ).await;

    let mut found_bail = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("baton was not passed") {
            found_bail = true;
        }
    }
    assert!(found_bail);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
