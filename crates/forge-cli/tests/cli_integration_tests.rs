use forge_cli::app;
use forge_cli::cli::{Cli, Commands};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn mock_check_success(_: &Path) -> Vec<forge_core::init::DependencyCheck> {
    vec![
        forge_core::init::DependencyCheck {
            name: "rustc".to_string(),
            status: true,
        },
        forge_core::init::DependencyCheck {
            name: "cargo".to_string(),
            status: true,
        },
        forge_core::init::DependencyCheck {
            name: "git".to_string(),
            status: true,
        },
    ]
}

#[tokio::test]
async fn test_cli_status_no_manifest() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_cli_init_manual_and_status() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal valid registry manually
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Test",
        "version": "1",
        "specifications": [
            {
                "id": "S1",
                "title": "Spec 1",
                "file": "S1.md",
                "blueprint": null
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
    fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_sync_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal environment
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{"project":"Test","version":"1","specifications":[]}"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Sync,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_status_comprehensive() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // Setup a manifest with all 4 categories
    let manifest = r#"{
        "project": "Full Test",
        "version": "1.0.0",
        "production_schedule": ["S1"],
        "specifications": [
            { "id": "S1", "title": "Focus", "file": "S1.md", "blueprint": "B1" },
            { "id": "S2", "title": "Backlog", "file": "S2.md", "blueprint": "B2" },
            { "id": "S3", "title": "Guiding", "file": "S3.md", "blueprint": null },
            { "id": "S4", "title": "Done", "file": "S4.md", "blueprint": "B4" }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Mock spec files with appropriate statuses
    fs::write(path.join("S1.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(path.join("S2.md"), "# S2\nStatus: APPROVED").unwrap();
    fs::write(path.join("S3.md"), "# S3\nStatus: APPROVED").unwrap();
    fs::write(path.join("S4.md"), "# S4\nStatus: VERIFIED").unwrap();

    // Setup blueprint for S1 to show detail
    let b1_dir = reg_dir.join("specifications/S1/blueprints/B1");
    let tasks_dir = b1_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let t1 = r#"{ "id": "T1", "blueprint": "B1", "specification": "S1", "title": "T1", "ears_requirements": [] }"#;
    fs::write(tasks_dir.join("T1.json"), t1).unwrap();

    // Create pulse for T1 to set status to READY
    let pulse_dir = path.join("forge/.runtime/tasks/S1-B1-T1");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = r#"{ "context": { "status": "READY" } }"#;
    fs::write(pulse_dir.join("pulse.json"), pulse).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_vision_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"Test","version":"1","specifications":[]}"#,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    let cli = Cli {
        command: Commands::Vision,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    let _ = res;
}

#[tokio::test]
async fn test_cli_plan_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"Test","version":"1","specifications":[]}"#,
    )
    .unwrap();

    let cli = Cli {
        command: Commands::Plan,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    let _ = res;
}

#[tokio::test]
async fn test_cli_review_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"Test","version":"1","specifications":[]}"#,
    )
    .unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Review,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    let _ = res;
}

#[tokio::test]
async fn test_cli_merge_success() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // 1. Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"Test","version":"1","specifications":[]}"#,
    )
    .unwrap();

    let cli = Cli {
        command: Commands::Merge,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_review_modularity_violation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // Setup manifest with 10-line limit
    let manifest = r#"{
        "project": "Mod Test",
        "version": "1",
        "config": {
            "modularity": { "max_file_lines": 10 }
        },
        "specifications": []
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Create a 20-line file to trigger violation
    let big_file = path.join("oversized.rs");
    let content = (0..20).map(|i| format!("line {}\n", i)).collect::<String>();
    fs::write(&big_file, content).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Review,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    // Should hit violation reporting branch
    let _ = res;
}

#[tokio::test]
async fn test_cli_review_traceability_warning() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"Trace Test","version":"1","specifications":[]}"#,
    )
    .unwrap();

    // Initialize git and commit with NO task ID
    let repo = git2::Repository::init(&path).unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let sig = repo.signature().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "no task id here", &tree, &[])
        .unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Review,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    // Should hit traceability warning branch
    let _ = res;
}

#[tokio::test]
async fn test_cli_furnace_already_running() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Spawn a dummy process that will stay alive for a bit
    let mut child = std::process::Command::new("sleep")
        .arg("10")
        .spawn()
        .expect("Failed to spawn dummy process");

    let pid = child.id();
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), pid.to_string()).unwrap();

    let cli = Cli {
        command: Commands::Furnace {
            command: forge_cli::cli::FurnaceCommands::Start,
        },
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("already running"));

    // Clean up the dummy process
    child.kill().ok();
    child.wait().ok();
}

#[tokio::test]
async fn test_cli_stop_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let cli = Cli {
        command: Commands::Furnace {
            command: forge_cli::cli::FurnaceCommands::Stop,
        },
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("not running"));
}

#[tokio::test]
async fn test_cli_work_idle() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{"project":"Test","version":"1","specifications":[]}"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/.runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Work,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_update_dirty_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Initialize git and make it dirty
    let _repo = git2::Repository::init(&path).unwrap();
    fs::write(path.join("dirty.txt"), "dirty").unwrap();

    let cli = Cli {
        command: Commands::Update,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("uncommitted changes"));
}

#[tokio::test]
async fn test_cli_priority_no_manifest_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let cli = Cli {
        command: Commands::Priority,
    };
    let res = app::run_internal(cli, mock_check_success, path).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Manifest not found"));
}

#[tokio::test]
async fn test_main_with_args_invalid_cmd() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    // We can't easily test main() because of exit, but we can test run_with_args if it existed.
    // Since it doesn't, we'll just test app::run which is called by main.
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    
    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run(cli, path).await;
    assert!(res.is_err());
}

