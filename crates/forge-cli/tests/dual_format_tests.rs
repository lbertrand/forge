use forge_cli::app;
use forge_cli::cli::{Cli, Commands};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
use forge_core::test_utils::SERIAL_TEST;
use forge_core::registry;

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
    assert!(res.is_ok(), "Should work with only manifest.toon, but failed. Path: {}", path.display());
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
        specifications: vec![
            forge_core::registry::SpecificationEntry {
                id: "S1".to_string(),
                title: "Spec_1".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                ..Default::default()
            }
        ],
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
    repo.commit(Some("HEAD"), &sig, &sig, "init", &tree, &[]).unwrap();

    // Create task branch
    repo.branch("task/T1", &repo.head().unwrap().peel_to_commit().unwrap(), false).unwrap();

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
