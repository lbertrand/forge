use forge_cli::commands::work::orchestrator::run_with_writer_inner;
use forge_cli::commands::work::worker::RealExecutor;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use std::process::Command;

fn setup_test_specs_and_blueprints(path: &Path, spec_id: &str, bp_id: &str) {
    let reg_dir = path.join("forge/registry");
    let spec_dir = reg_dir.join("specifications").join(spec_id);
    let bp_dir = spec_dir.join("blueprints").join(bp_id);
    fs::create_dir_all(&bp_dir).unwrap();
    fs::write(
        spec_dir.join("specification.md"),
        format!("# {}\nStatus: APPROVED", spec_id),
    )
    .unwrap();
    fs::write(
        bp_dir.join("blueprint.md"),
        format!("# {}\nStatus: APPROVED", bp_id),
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
}

#[tokio::test]
async fn test_governor_prioritization() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();

    // 0. Initialize git repo (required for worktrees)
    Command::new("git")
        .arg("init")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "Test User"])
        .current_dir(path)
        .output()
        .unwrap();
    // Create initial commit
    fs::write(path.join("README.md"), "test").unwrap();
    Command::new("git")
        .arg("add")
        .arg(".")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "initial"])
        .current_dir(path)
        .output()
        .unwrap();

    // 1. Setup Manifest with schedule prioritizing S2 over S1
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = registry::Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        production_schedule: Some(vec!["S0002".to_string(), "S0001".to_string()]),
        specifications: vec![
            registry::SpecificationEntry {
                id: "S0001".to_string(),
                title: "S1".to_string(),
                blueprints: vec![registry::BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![registry::TaskEntry {
                        id: "T01".to_string(),
                        title: "T1".to_string(),
                        status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            },
            registry::SpecificationEntry {
                id: "S0002".to_string(),
                title: "S2".to_string(),
                blueprints: vec![registry::BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![registry::TaskEntry {
                        id: "T01".to_string(),
                        title: "T1".to_string(),
                        status: TaskStatus::Ready,
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

    // 2. Setup Tasks
    let b1_tasks = reg_dir.join("specifications/S0001/blueprints/B001/tasks");
    let b2_tasks = reg_dir.join("specifications/S0002/blueprints/B001/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    fs::create_dir_all(&b2_tasks).unwrap();
    setup_test_specs_and_blueprints(path, "S0001", "B001");
    setup_test_specs_and_blueprints(path, "S0002", "B001");

    let t1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let t2 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0002".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    registry::write_task(&b1_tasks.join("T01.md"), &t1, None).unwrap();
    registry::write_task(&b2_tasks.join("T01.md"), &t2, None).unwrap();

    // Commit tasks so they are in the worktree
    Command::new("git")
        .arg("add")
        .arg(".")
        .current_dir(path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "add tasks"])
        .current_dir(path)
        .output()
        .unwrap();

    // 3. Mock furnace and agent
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

    // Create a mock gemini binary (shell script)
    let mock_gemini = path.join("mock_gemini.sh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(
            &mock_gemini,
            "#!/bin/sh\necho \"Pulse starting...\"\necho \"pulse COMPLETED\"\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&mock_gemini).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&mock_gemini, perms).unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &mock_gemini);
        std::env::set_var("FORGE_FORCE_CLI", "gemini");
        std::env::remove_var("FORGE_AGY_BINARY");
    }

    // 4. Run Governor for 1 pulse and check output
    let mut buffer = Vec::new();
    let manifest = registry::read_manifest(&path.join("forge/registry/manifest.json")).unwrap();
    println!(
        "Manifest specifications: {:?}",
        manifest
            .specifications
            .iter()
            .map(|s| &s.id)
            .collect::<Vec<_>>()
    );
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");
    let _result = run_with_writer_inner(
        &RealExecutor,
        path.to_path_buf(),
        &mut buffer,
        reader,
        shutdown_rx,
    )
    .await;

    let output = String::from_utf8(buffer).unwrap();

    // S0002 is prioritized — the governor should pick S0002-B001-T01 first.
    // Since the orchestrator processes one task per call, only S0002 should appear.
    assert!(
        output.contains("S0002-B001-T01"),
        "S0002-B001-T01 should be processed first. Output: {}",
        output
    );
    assert!(
        !output.contains("S0001-B001-T01"),
        "S0001-B001-T01 should NOT be processed in the first pulse. Output: {}",
        output
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_governor_rework_loop() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();

    // 1. Setup git and manifest
    Command::new("git")
        .arg("init")
        .current_dir(path)
        .output()
        .unwrap();
    fs::create_dir_all(path.join("forge/registry/specifications/S0001/blueprints/B001/tasks"))
        .unwrap();
    setup_test_specs_and_blueprints(path, "S0001", "B001");

    let manifest = registry::Manifest {
        project: "Test".to_string(),
        specifications: vec![registry::SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![registry::BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![registry::manifest::TaskEntry {
                    id: "T01".to_string(),
                    status: registry::TaskStatus::Proposed,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    registry::write_manifest(&path.join("forge/registry/manifest.json"), &manifest).unwrap();

    // 2. Setup Task in PROPOSED status
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let t1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: registry::TaskStatus::Proposed,
        ..Default::default()
    };
    registry::write_task(&task_path, &t1, None).unwrap();

    // 3. Setup Pulse state
    let pulse = registry::TaskPulse {
        context: Some(registry::pulse::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::Proposed,
            status: Some(registry::TaskStatus::Proposed),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(path, "S0001-B001-T01").unwrap();

    // 4. Mock furnace and agent
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

    let mock_gemini = path.join("mock_gemini.sh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(
            &mock_gemini,
            "#!/bin/sh\necho \"Pulse starting...\"\necho \"pulse COMPLETED\"\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&mock_gemini).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&mock_gemini, perms).unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &mock_gemini);
        std::env::set_var("FORGE_FORCE_CLI", "gemini");
        std::env::remove_var("FORGE_AGY_BINARY");
    }

    // 5. Run Governor with 'r' input (rework)
    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"r\nPlease fix the things\n");

    run_with_writer_inner(
        &RealExecutor,
        path.to_path_buf(),
        &mut buffer,
        reader,
        shutdown_rx,
    )
    .await
    .unwrap();

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }

    // 6. Verify results
    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, registry::TaskStatus::Ready);

    let updated_pulse = registry::TaskPulse::read(path, "S0001-B001-T01").unwrap();
    let ctx = updated_pulse.context.unwrap();
    assert_eq!(
        ctx.phase,
        forge_core::pure::task_machine::PulsePhase::ReworkRequired
    );
    assert_eq!(ctx.rework_count, 1);
}

#[tokio::test]
async fn test_governor_stuck_recovery() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();

    // 1. Setup git and manifest
    Command::new("git")
        .arg("init")
        .current_dir(path)
        .output()
        .unwrap();
    fs::create_dir_all(path.join("forge/registry/specifications/S0001/blueprints/B001/tasks"))
        .unwrap();
    setup_test_specs_and_blueprints(path, "S0001", "B001");

    let manifest = registry::Manifest {
        project: "Test".to_string(),
        specifications: vec![registry::SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![registry::BlueprintEntry {
                id: "B001".to_string(),
                tasks: vec![registry::manifest::TaskEntry {
                    id: "T01".to_string(),
                    status: registry::TaskStatus::Proposed,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    registry::write_manifest(&path.join("forge/registry/manifest.json"), &manifest).unwrap();

    // 2. Setup Task in STUCK status
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let t1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: registry::TaskStatus::Stuck,
        ..Default::default()
    };
    registry::write_task(&task_path, &t1, None).unwrap();

    // 3. Setup Pulse state
    let pulse_dir = path.join("forge/.runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_path = pulse_dir.join("pulse.json");
    let pulse = registry::TaskPulse {
        context: Some(registry::pulse::PulseContext {
            status: Some(registry::TaskStatus::Stuck),
            phase: forge_core::pure::task_machine::PulsePhase::Idle,
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(&pulse_path, serde_json::to_string(&pulse).unwrap()).unwrap();

    // 4. Manually verify transition_task(STUCK -> IN_PROGRESS) with Governor role
    // In a real Governor loop, this would happen if a Planner marked it ready or if forced.
    // Here we just verify the tool-layer allows it for Governor.

    // We can use the forge_core function directly since furnace also uses it.
    registry::transition_task(
        &task_path,
        registry::TaskStatus::Stuck,
        registry::TaskStatus::InProgress,
        Some(registry::AgentRole::Governor),
        Some("S0001-B001-T01"),
        None,
    )
    .expect("Governor should be able to recover STUCK task");

    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, registry::TaskStatus::InProgress);
}
