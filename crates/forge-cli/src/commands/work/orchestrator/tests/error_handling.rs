use super::*;

#[tokio::test]
async fn test_orchestrator_worker_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_manifest(
        &path,
        vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
    );

    // Force failure by providing an invalid binary
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/path");
    }

    let b1_tasks = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    let t1 = Task {
        id: "B1-T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    let mut buffer = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;
    assert!(result.is_ok()); // Error handled per-task

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_worker_panic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Special case: We DON'T use setup_manifest so we can test furnace failure
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = registry::Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

    let b1_tasks = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    let t1 = Task {
        id: "B1-T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    // No furnace lock -> fails in ensure_furnace_running_in_dir

    let mut buffer = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_orchestrator_dead_letter_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_manifest(
        &path,
        vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
    );
    setup_mock_gemini(&path);

    let b1_tasks = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    let t1 = Task {
        id: "B1-T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    // Create workspace task that has LOGICALLY_IMPOSSIBLE verdict
    let ws_task_dir =
        path.join("forge/.runtime/workspaces/B1-T1/forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = t1.clone();
    ws_task.status = TaskStatus::Completed;
    ws_task.findings.push(registry::Finding {
        agent: "smith".to_string(),
        verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
        ..Default::default()
    });
    fs::write(
        ws_task_dir.join("B1-T1.json"),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;

    // Original task should be DEAD-LETTER
    let updated: Task =
        serde_json::from_str(&fs::read_to_string(b1_tasks.join("B1-T1.json")).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_escalate_dead_letter_direct() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_manifest(
        &path,
        vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
    );
    setup_mock_gemini(&path);

    let b1_tasks = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    let t1 = Task {
        id: "B1-T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::DeadLetter,
        ..Default::default()
    };
    let task_path = b1_tasks.join("B1-T1.json");
    registry::write_task(&task_path, &t1).unwrap();
    let blueprint_path = path.join("forge/registry/blueprints/B1/manifest.json");
    fs::create_dir_all(blueprint_path.parent().unwrap()).unwrap();
    fs::write(blueprint_path, "{}").unwrap();

    let mut buffer = Vec::new();
    // This should trigger escalate_dead_letter
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 1).await;

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Spawning PLANNER for DEAD-LETTER resolution"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_handles_review_start_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_manifest(
        &path,
        vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
    );
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/path");
    }
    let b1_tasks = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    let t1 = Task {
        id: "B1-T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();
    let mut buffer = Vec::new();
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;
    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_handles_workspace_sync_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_manifest(
        &path,
        vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
    );
    setup_mock_gemini(&path);
    let b1_tasks = path.join("forge/registry/blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    let t1 = Task {
        id: "B1-T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;
    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
