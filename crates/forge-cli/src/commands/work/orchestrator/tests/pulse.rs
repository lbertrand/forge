use super::*;
use forge_core::registry::{Blueprint, Manifest};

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
    let proposed = vec![];
    let review = vec!["B1-T1".to_string()];
    let ready = vec!["B1-T2".to_string()];

    // Not interactive
    let mut reader = std::io::Cursor::new("");
    assert!(
        handle_interactive_pulse(
            &mut buffer,
            false,
            &proposed,
            &review,
            &ready,
            &mut reader,
            false
        )
        .unwrap()
    );

    // Interactive, say Yes
    let mut reader = std::io::Cursor::new("y\n");
    assert!(
        handle_interactive_pulse(
            &mut buffer,
            true,
            &proposed,
            &review,
            &ready,
            &mut reader,
            false
        )
        .unwrap()
    );
    let output = String::from_utf8(buffer.clone()).unwrap();
    assert!(output.contains("Proceed with pulse?"));

    // Interactive, say No
    buffer.clear();
    let mut reader = std::io::Cursor::new("n\n");
    assert!(
        !handle_interactive_pulse(
            &mut buffer,
            true,
            &proposed,
            &review,
            &ready,
            &mut reader,
            false
        )
        .unwrap()
    );

    // Force yes
    buffer.clear();
    let mut reader = std::io::Cursor::new("");
    assert!(
        handle_interactive_pulse(
            &mut buffer,
            true,
            &proposed,
            &review,
            &ready,
            &mut reader,
            true
        )
        .unwrap()
    );
}

#[tokio::test]
async fn test_orchestrator_prefers_toon() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup with normal helper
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

    // Create spec file
    fs::write(path.join("S1.md"), "# S1").unwrap();

    // 2. Convert manifest to TOON and remove JSON
    let reg_dir = path.join("forge/registry");
    let manifest_json = reg_dir.join("manifest.json");
    let manifest: Manifest = registry::read_manifest(&manifest_json).unwrap();
    let toon_content = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), toon_content).unwrap();
    fs::remove_file(&manifest_json).unwrap();

    // 3. Setup blueprint directory and TOON manifest
    let b1_dir = reg_dir.join("blueprints/B1");
    fs::create_dir_all(&b1_dir).unwrap();
    let blueprint = Blueprint {
        id: "B1".to_string(),
        ..Default::default()
    };
    let b_toon_content = toon_format::encode_default(&blueprint).unwrap();
    fs::write(b1_dir.join("manifest.toon"), b_toon_content).unwrap();

    let mut buffer = Vec::new();
    let res = run_with_writer(path, &mut buffer, false, Some(1), 1, false, 100).await;
    assert!(res.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Facility IDLE")); // No tasks in TOON manifest

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
