use super::*;

#[tokio::test]
async fn test_governor_promotes_tasks() {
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
        status: TaskStatus::Pending,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    let mut buffer = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, Some(1), 1, false, None).await;
    assert!(result.is_ok());

    let updated: Task =
        serde_json::from_str(&fs::read_to_string(b1_tasks.join("B1-T1.json")).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_promotion_complex() {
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
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Pending,
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    registry::write_task(&b1_tasks.join("T1.json"), &t1).unwrap();
    registry::write_task(&b1_tasks.join("T2.json"), &t2).unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, None).await;

    let t2_up: Task =
        serde_json::from_str(&fs::read_to_string(b1_tasks.join("T2.json")).unwrap()).unwrap();
    assert_eq!(t2_up.status, TaskStatus::Ready);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_skips_blueprint_without_tasks_dir() {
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

    // Create blueprint dir but NO tasks subdir
    fs::create_dir_all(path.join("forge/registry/blueprints/B1")).unwrap();

    let mut buffer = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, Some(1), 1, false, None).await;
    assert!(result.is_ok());
}
