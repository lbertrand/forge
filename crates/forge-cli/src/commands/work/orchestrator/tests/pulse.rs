use super::*;

#[tokio::test]
async fn test_orchestrator_max_pulses() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_manifest(&path, vec![]);
    setup_mock_gemini(&path);

    let mut buffer = Vec::new();
    let result = run_with_writer(path, &mut buffer, false, Some(0), 1, false, 100).await;
    assert!(result.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Pulse limit reached (0)."));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_dead_letter_logging() {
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
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Logical impossibility detected"));
    assert!(output.contains("Spawning Planner"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_max_pulses_limit() {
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
    // Only 1 pulse allowed, must be continuous to reach the limit check at top of loop
    let result = run_with_writer(path, &mut buffer, true, Some(1), 1, false, 100).await;
    assert!(result.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Pulse limit reached (1)."));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_full_pulse() {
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

    let t2 = Task {
        id: "B1-T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T2.json"), &t2).unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 1).await;
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Processing 1 REVIEW and 1 READY tasks."));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[test]
fn test_handle_interactive_pulse() {
    let mut buffer = Vec::new();
    let review = vec!["B1-T1".to_string()];
    let ready = vec!["B1-T2".to_string()];

    // Not interactive
    let mut reader = std::io::Cursor::new("");
    assert!(
        handle_interactive_pulse(&mut buffer, false, &review, &ready, &mut reader, false).unwrap()
    );

    // Interactive, say Yes
    let mut reader = std::io::Cursor::new("y\n");
    assert!(
        handle_interactive_pulse(&mut buffer, true, &review, &ready, &mut reader, false).unwrap()
    );
    let output = String::from_utf8(buffer.clone()).unwrap();
    assert!(output.contains("Proceed with pulse?"));

    // Interactive, say No
    buffer.clear();
    let mut reader = std::io::Cursor::new("n\n");
    assert!(
        !handle_interactive_pulse(&mut buffer, true, &review, &ready, &mut reader, false).unwrap()
    );

    // Force yes
    buffer.clear();
    let mut reader = std::io::Cursor::new("");
    assert!(
        handle_interactive_pulse(&mut buffer, true, &review, &ready, &mut reader, true).unwrap()
    );
}
