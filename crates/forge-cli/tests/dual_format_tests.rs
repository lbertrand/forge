use forge_cli::app;
use forge_cli::cli::{Cli, Commands};
use forge_core::registry;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn mock_check_success(_: &Path) -> Vec<forge_core::init::DependencyCheck> {
    vec![]
}

#[tokio::test]
async fn test_cli_status_prefers_toon() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = forge_core::registry::Manifest {
        project: "TOON".to_string(),
        version: "1".to_string(),
        specifications: vec![],
        ..Default::default()
    };

    // Create manifest.json as project "JSON"
    let mut manifest_json_struct = manifest.clone();
    manifest_json_struct.project = "JSON".to_string();
    let manifest_json = serde_json::to_string(&manifest_json_struct).unwrap();
    fs::write(reg_dir.join("manifest.json"), manifest_json).unwrap();

    // Create manifest.toon as project "TOON"
    let manifest_toon = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), manifest_toon).unwrap();

    let cli = Cli {
        command: Commands::Status,
    };

    let res = app::run_internal(cli, mock_check_success, path).await;
    if let Err(e) = &res {
        eprintln!("Error: {}", e);
    }
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_status_works_with_only_toon() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = forge_core::registry::Manifest {
        project: "ONLY_TOON".to_string(),
        version: "1".to_string(),
        specifications: vec![],
        ..Default::default()
    };
    let manifest_toon = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), manifest_toon).unwrap();

    let cli = Cli {
        command: Commands::Status,
    };

    let res = app::run_internal(cli, mock_check_success, path.clone()).await;

    if let Err(e) = &res {
        eprintln!("Error: {}", e);
    }
    assert!(
        res.is_ok(),
        "Should work with only manifest.toon, but failed. Path: {}",
        path.display()
    );
}

#[tokio::test]
async fn test_cli_priority_works_with_toon() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = forge_core::registry::Manifest {
        project: "PRIORITY_TOON".to_string(),
        version: "1".to_string(),
        specifications: vec![],
        ..Default::default()
    };
    let manifest_toon = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), manifest_toon).unwrap();

    let cli = Cli {
        command: Commands::Priority,
    };

    let res = app::run_internal(cli, mock_check_success, path.clone()).await;

    if let Err(e) = &res {
        eprintln!("Error: {}", e);
    }
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_merge_works_with_toon() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    let b1_tasks_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks_dir).unwrap();

    let manifest = forge_core::registry::Manifest {
        project: "MERGE_TOON".to_string(),
        version: "1".to_string(),
        specifications: vec![forge_core::registry::SpecificationEntry {
            id: "S1".to_string(),
            title: "Spec_1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let manifest_toon = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), &manifest_toon).unwrap();

    let task = forge_core::registry::Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        title: "Test_Task".to_string(),
        status: forge_core::pure::task_machine::TaskStatus::Approved,
        ears_requirements: vec!["Requirement_1".to_string()],
        ..Default::default()
    };
    registry::write_task(&b1_tasks_dir.join("T1.toon"), &task).unwrap();
    let toon_path = b1_tasks_dir.join("T1.toon");
    assert!(toon_path.exists());
    let task_toon = fs::read_to_string(&toon_path).unwrap();

    // Mock git for merge
    let repo = git2::Repository::init(&path).unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test").unwrap();
    config.set_str("user.email", "test@example.com").unwrap();

    // Initial commit
    let mut index = repo.index().unwrap();
    fs::write(path.join("README.md"), "test").unwrap();
    index.add_path(Path::new("README.md")).unwrap();
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let sig = repo.signature().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "init", &tree, &[])
        .unwrap();

    // Create task branch
    repo.branch(
        "task/T1",
        &repo.head().unwrap().peel_to_commit().unwrap(),
        false,
    )
    .unwrap();

    let cli = Cli {
        command: Commands::Merge,
    };

    let res = app::run_internal(cli, mock_check_success, path.clone()).await;

    if let Err(e) = &res {
        eprintln!("Manifest TOON content:\n{}", manifest_toon);
        eprintln!("Task TOON content:\n{}", task_toon);
        eprintln!("Error: {}", e);
    }
    assert!(res.is_ok());

    // Verify task status was updated in .toon file
    let updated_task_content = fs::read_to_string(b1_tasks_dir.join("T1.toon")).unwrap();
    assert!(updated_task_content.contains("status: COMPLETED"));
}

#[tokio::test]
async fn test_cli_work_with_mixed_registry() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    let b1_tasks_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks_dir).unwrap();

    // 1. Manifest as TOON
    let manifest = forge_core::registry::Manifest {
        project: "WORK_MIXED".to_string(),
        version: "1".to_string(),
        specifications: vec![forge_core::registry::SpecificationEntry {
            id: "S1".to_string(),
            title: "Spec_1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let manifest_toon = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), &manifest_toon).unwrap();

    // 2. Blueprint manifest as JSON
    let blueprint = forge_core::registry::Blueprint {
        id: "B1".to_string(),
        title: "Blueprint 1".to_string(),
        specification: "S1".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("blueprints/B1/manifest.json"),
        serde_json::to_string(&blueprint).unwrap(),
    )
    .unwrap();
    fs::write(reg_dir.join("blueprints/B1/blueprint.md"), "# B1").unwrap();
    fs::write(path.join("S1.md"), "# S1").unwrap();

    // 3. Task T1 as JSON (PROPOSED)
    let task1 = forge_core::registry::Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        title: "Task 1 JSON".to_string(),
        status: forge_core::pure::task_machine::TaskStatus::Pending,
        ..Default::default()
    };
    fs::write(
        b1_tasks_dir.join("T1.json"),
        serde_json::to_string(&task1).unwrap(),
    )
    .unwrap();

    // 4. Task T2 as TOON (PROPOSED)
    let task2 = forge_core::registry::Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        title: "Task 2 TOON".to_string(),
        status: forge_core::pure::task_machine::TaskStatus::Pending,
        ..Default::default()
    };
    let task2_toon = toon_format::encode_default(&task2).unwrap();
    fs::write(b1_tasks_dir.join("T2.toon"), &task2_toon).unwrap();

    // Mock git root so orchestrator can find it
    let _repo = git2::Repository::init(&path).unwrap();

    // Manually create furnace lock to bypass orchestrator trying to launch it in tests
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "999999").unwrap();

    let cli = Cli {
        command: Commands::Work {
            continuous: true,
            max_pulses: Some(1),
            max_agents_per_pulse: 0,
            max_concurrent_tasks: 1,
        },
    };

    let res = app::run_internal(cli, mock_check_success, path.clone()).await;
    assert!(res.is_ok());

    // Verify both tasks were promoted to READY (because they have no dependencies)
    let t1_updated: forge_core::registry::Task =
        registry::read_task(&b1_tasks_dir.join("T1.json")).unwrap();
    let t2_updated: forge_core::registry::Task =
        registry::read_task(&b1_tasks_dir.join("T2.toon")).unwrap();

    assert_eq!(t1_updated.status, forge_core::pure::task_machine::TaskStatus::Ready);
    assert_eq!(t2_updated.status, forge_core::pure::task_machine::TaskStatus::Ready);
}

#[tokio::test]
async fn test_cli_sync_with_mixed_registry() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    let b1_tasks_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b1_tasks_dir).unwrap();

    // 1. Manifest as TOON
    let manifest = forge_core::registry::Manifest {
        project: "SYNC_MIXED".to_string(),
        version: "1".to_string(),
        specifications: vec![forge_core::registry::SpecificationEntry {
            id: "S1".to_string(),
            title: "Spec_1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let manifest_toon = toon_format::encode_default(&manifest).unwrap();
    fs::write(reg_dir.join("manifest.toon"), &manifest_toon).unwrap();

    // 2. Blueprint with markdown
    let blueprint_md = "
# Blueprint 1
Status: Implementation

## Tasks
| ID | Title | Status |
|---|---|---|
";
    fs::write(reg_dir.join("blueprints/B1/blueprint.md"), blueprint_md).unwrap();
    fs::write(path.join("S1.md"), "# S1").unwrap();
    
    // Create .gitignore to ignore forge/.runtime/
    fs::write(path.join(".gitignore"), "forge/.runtime/\n").unwrap();
    
    // Also need a blueprint manifest for SyncTool to work correctly
    let blueprint = forge_core::registry::Blueprint {
        id: "B1".to_string(),
        title: "Blueprint 1".to_string(),
        specification: "S1".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("blueprints/B1/manifest.json"),
        serde_json::to_string(&blueprint).unwrap(),
    )
    .unwrap();

    // 3. Task T1 as JSON
    let task1 = forge_core::registry::Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        title: "Task 1 JSON".to_string(),
        status: forge_core::pure::task_machine::TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(
        b1_tasks_dir.join("T1.json"),
        serde_json::to_string(&task1).unwrap(),
    )
    .unwrap();

    // 4. Task T2 as TOON
    let task2 = forge_core::registry::Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        title: "Task 2 TOON".to_string(),
        status: forge_core::pure::task_machine::TaskStatus::Pending,
        ..Default::default()
    };
    let task2_toon = toon_format::encode_default(&task2).unwrap();
    fs::write(b1_tasks_dir.join("T2.toon"), &task2_toon).unwrap();

    // Mock git root and make it "sanitary" using shell commands to be sure
    let _repo = git2::Repository::init(&path).unwrap();
    let git_config = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "Git command failed: git -C {:?} {:?}", path, args);
    };

    git_config(&["config", "user.name", "Test"]);
    git_config(&["config", "user.email", "test@example.com"]);
    git_config(&["add", "-A"]);
    git_config(&["commit", "-m", "initial"]);

    // Sanitize to be absolutely sure
    let ws = forge_core::workspace::WorkspaceManager::new(&path);
    ws.sanitize().unwrap();

    let cli = Cli {
        command: Commands::Sync,
    };

    let res = app::run_internal(cli, mock_check_success, path.clone()).await;
    assert!(res.is_ok());

    // Verify blueprint.md was updated with both tasks
    let updated_md = fs::read_to_string(reg_dir.join("blueprints/B1/blueprint.md")).unwrap();
    assert!(updated_md.contains("T1"));
    assert!(updated_md.contains("Task 1 JSON"));
    assert!(updated_md.contains("T2"));
    assert!(updated_md.contains("Task 2 TOON"));
}
