use super::*;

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
        blueprint_path: &root.join("forge/registry/blueprints/B1/manifest.json"),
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
        blueprint_path: &root.join("forge/registry/blueprints/B1/manifest.json"),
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
        blueprint_path: &root.join("forge/registry/blueprints/B1/manifest.json"),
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
async fn test_handle_task_error_pulse_read_fail() {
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

    // Create pulse as corrupt file to trigger read error
    let pulse_dir = root.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();
    fs::write(pulse_dir.join("T1.json"), "INVALID").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id: "T1",
        task_path: &task_path,
        blueprint_path: &root.join("forge/registry/blueprints/B1/manifest.json"),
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
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("expected value"));
}
