use super::*;

#[tokio::test]
async fn test_orchestrator_identifies_proposed_tasks() {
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
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("B1-T1.json"), &t1).unwrap();

    let mut buffer = Vec::<u8>::new();
    // Non-interactive should just log that it's proposed.
    // We use continuous: false to run exactly one loop.
    let _ = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 1).await;
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Task is PROPOSED. Awaiting Director approval."));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_proposed_task_with_findings() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let task_path = path.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    registry::write_task(&task_path, &task).unwrap();

    let mut pulse = registry::TaskPulse::default();
    pulse.findings.push(registry::Finding {
        agent: "smith".to_string(),
        verdict: "PASS".to_string(),
        details: "Work complete".to_string(),
        ..Default::default()
    });
    pulse.write(&path, "T1").unwrap();

    let workspace_path = path.join("ws");
    fs::create_dir_all(&workspace_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: &path,
        task_id: "T1",
        task_path: &task_path,
        blueprint_path: &path.join("manifest.json"),
        workspace_path: &workspace_path,
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    // Test non-interactive path to cover findings display logic branches (partially)
    process_proposed_task(paths, &tx, false).await.unwrap();
    drop(tx);

    let mut messages = Vec::new();
    while let Some(msg) = rx.recv().await {
        messages.push(msg);
    }
    assert!(messages.iter().any(|m| m.contains("Task is PROPOSED")));
}

#[tokio::test]
async fn test_process_proposed_task_with_review() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let task_path = path.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    registry::write_task(&task_path, &task).unwrap();

    let mut pulse = registry::TaskPulse::default();
    let mut quality_gates = std::collections::BTreeMap::new();
    quality_gates.insert("coverage".to_string(), "PASS".to_string());
    pulse.review = Some(registry::ReviewPackage {
        summary: "excellent work".to_string(),
        verdict: "PASS".to_string(),
        quality_gates,
        ..Default::default()
    });
    pulse.write(&path, "T1").unwrap();

    let paths = TaskPulsePaths {
        cwd: &path,
        task_id: "T1",
        task_path: &task_path,
        blueprint_path: &path.join("manifest.json"),
        workspace_path: &path.join("ws"),
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    process_proposed_task(paths, &tx, false).await.unwrap();
}
