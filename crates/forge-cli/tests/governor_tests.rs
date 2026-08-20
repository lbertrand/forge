use forge_cli::commands::work::orchestrator::run_with_writer_inner;
use forge_cli::commands::work::worker::MockExecutor;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry;
use forge_core::sandbox::Sandbox;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use std::process::Command;

fn setup_test_specs_and_blueprints(root: &Path, spec_id: &str, bp_id: &str) {
    let spec_dir = root.join("forge/registry/specifications").join(spec_id);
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
}

#[tokio::test]
async fn test_governor_prioritization() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let sandbox = Sandbox::new();
    let path = sandbox.path();

    // 1. Setup git and registry via Sandbox
    sandbox.init_git().unwrap();
    // Configure git for commits
    Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "Test User"])
        .current_dir(&path)
        .output()
        .unwrap();

    // 2. Setup Manifest with schedule prioritizing S2 over S1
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
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();
    sandbox
        .write_file("forge/registry/vision.md", "# Vision")
        .unwrap();

    // 3. Setup Tasks and Mock Specs/Blueprints
    setup_test_specs_and_blueprints(&path, "S0001", "B001");
    setup_test_specs_and_blueprints(&path, "S0002", "B001");

    let b1_tasks = reg_dir.join("specifications/S0001/blueprints/B001/tasks");
    let b2_tasks = reg_dir.join("specifications/S0002/blueprints/B001/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    fs::create_dir_all(&b2_tasks).unwrap();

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

    // Commit to worktree
    Command::new("git")
        .arg("add")
        .arg(".")
        .current_dir(&path)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "initial"])
        .current_dir(&path)
        .output()
        .unwrap();

    // 4. Runtime state (agent execution is stubbed by MockExecutor, so no CLI on disk)
    fs::create_dir_all(path.join("forge/_runtime")).unwrap();
    fs::write(path.join("forge/_runtime/furnace.lock"), "1234").unwrap();

    // 5. Run Governor
    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");

    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let _ = tx.send(true);
    });

    run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx)
        .await
        .unwrap();

    let output = String::from_utf8(buffer).unwrap();

    // Verify S2 was prioritized
    assert!(output.contains("S0002-B001-T01"));
    assert!(!output.contains("S0001-B001-T01"));

    // The stub records what it was asked to run, so assert on the spawn directly
    // rather than only on the log text.
    let spawned: Vec<_> = executor
        .spawned_configs()
        .iter()
        .filter_map(|c| c.global_id.clone())
        .collect();
    assert_eq!(spawned, vec!["S0002-B001-T01".to_string()]);
}

#[tokio::test]
async fn test_governor_rework_loop() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let sandbox = Sandbox::new();
    let path = sandbox.path();

    // 1. Setup git and registry (agent execution is stubbed by MockExecutor)
    sandbox.init_git().unwrap();
    sandbox.init_registry("ReworkTest").unwrap();
    setup_test_specs_and_blueprints(&path, "S0001", "B001");

    // 2. Setup Task and Pulse in PROPOSED status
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

    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    fs::create_dir_all(task_path.parent().unwrap()).unwrap();
    let t1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: registry::TaskStatus::Proposed,
        ..Default::default()
    };
    registry::write_task(&task_path, &t1, None).unwrap();

    let pulse = registry::TaskPulse {
        context: Some(registry::pulse::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::Proposed,
            status: Some(registry::TaskStatus::Proposed),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "S0001-B001-T01").unwrap();

    // Mock furnace
    fs::write(path.join("forge/_runtime/furnace.lock"), "1234").unwrap();

    // 3. Run Governor with 'r' input
    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"r\nPlease fix the things\n");

    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let _ = tx.send(true);
    });

    run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx)
        .await
        .unwrap();

    // 4. Verify results
    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, registry::TaskStatus::Ready);

    let updated_pulse = registry::TaskPulse::read(&path, "S0001-B001-T01").unwrap();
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
    let sandbox = Sandbox::new();
    let path = sandbox.path();

    // 1. Setup environment
    sandbox.init_git().unwrap();
    sandbox.init_registry("StuckRecovery").unwrap();
    setup_test_specs_and_blueprints(&path, "S0001", "B001");

    // 2. Setup Task and Pulse in STUCK status
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    fs::create_dir_all(task_path.parent().unwrap()).unwrap();
    let t1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: registry::TaskStatus::Stuck,
        ..Default::default()
    };
    registry::write_task(&task_path, &t1, None).unwrap();

    let pulse = registry::TaskPulse {
        context: Some(registry::pulse::PulseContext {
            status: Some(registry::TaskStatus::Stuck),
            phase: forge_core::pure::task_machine::PulsePhase::Idle,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "S0001-B001-T01").unwrap();

    // 3. Verify Governor recovery via transition_task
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
