use forge_cli::commands::work::orchestrator::run_with_writer;
use forge_core::pure::task_machine::TaskStatus;
use forge_core::registry;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::process::Command;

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
    registry::write_task(&b1_tasks.join("T01.json"), &t1, None).unwrap();
    registry::write_task(&b2_tasks.join("T01.json"), &t2, None).unwrap();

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
        std::env::set_var("FORGE_NON_INTERACTIVE", "1");
    }

    // 4. Run Governor for 1 pulse and check output
    let mut buffer = Vec::new();
    // run_with_writer(cwd, continuous, interactive, max_concurrent, max_agents, writer)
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
    let _result = run_with_writer(path.to_path_buf(), &mut buffer, 50, shutdown_rx).await;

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

    // Clean up
    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_NON_INTERACTIVE");
    }
}
