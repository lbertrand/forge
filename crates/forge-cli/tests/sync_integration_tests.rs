use forge_cli::app;
use forge_cli::cli::{Cli, Commands};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn mock_check_success(_: &Path) -> Vec<forge_core::init::DependencyCheck> {
    vec![]
}

#[tokio::test]
async fn test_cli_status_warns_on_missing_task() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // Setup manifest with a task that doesn't exist on disk
    let manifest = r#"{
        "project": "Sync Test",
        "version": "1.0.0",
        "specifications": [
            {
                "id": "S1",
                "title": "Spec 1",
                "file": "S1.md",
                "blueprints": [
                    {
                        "id": "B1",
                        "title": "BP 1",
                        "tasks": [
                            { "id": "T1", "title": "Missing Task" }
                        ]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let spec_dir = reg_dir.join("specifications/S1");
    fs::create_dir_all(&spec_dir).unwrap();
    fs::write(spec_dir.join("specification.md"), "# S1\nStatus: APPROVED").unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let _cli = Cli {
        command: Commands::Status,
    };

    let mut output = Vec::new();
    let res = forge_cli::commands::status::run_with_writer(path, &mut output);
    assert!(res.is_ok());

    let output_str = String::from_utf8(output).unwrap();
    assert!(output_str.contains("Registry Consistency Warnings:"));
    assert!(output_str.contains("MISSING_FILE: Task S1/B1/T1 in manifest but missing on disk."));
    assert!(output_str.contains("MISSING_FILE: Product Vision (vision.md) missing on disk."));
}

#[tokio::test]
async fn test_cli_work_aborts_on_inconsistency() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    let spec_dir = reg_dir.join("specifications/S1");
    let bp_dir = spec_dir.join("blueprints/B1");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    // Setup manifest
    let manifest = r#"{
        "project": "Work Sync Test",
        "version": "1.0.0",
        "specifications": [
            {
                "id": "S1",
                "title": "Spec 1",
                "file": "S1.md",
                "blueprints": [
                    {
                        "id": "B1",
                        "title": "BP 1",
                        "tasks": [
                            { "id": "T1", "title": "Dangling Dep Task" }
                        ]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let spec_dir = reg_dir.join("specifications/S1");
    fs::create_dir_all(&spec_dir).unwrap();
    fs::write(spec_dir.join("specification.md"), "# S1\nStatus: APPROVED").unwrap();

    // Create a task file with a dangling dependency
    let t1 = r#"{
        "id": "T1",
        "blueprint": "B1",
        "specification": "S1",
        "title": "Dangling Dep Task",
        "depends_on": ["NON_EXISTENT"],
        "ears_requirements": []
    }"#;
    fs::write(tasks_dir.join("T1.json"), t1).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Work,
    };

    let res = app::run_internal(cli, mock_check_success, path).await;
    if let Err(ref e) = res {
        println!("Error: {}", e);
    }
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Registry inconsistency audit failed")
    );
}

#[tokio::test]
async fn test_cli_work_shows_ears_warnings() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    let spec_dir = reg_dir.join("specifications/S1");
    fs::create_dir_all(&spec_dir).unwrap();

    // Setup manifest
    let manifest = r#"{
        "project": "EARS Warning Test",
        "version": "1.0.0",
        "specifications": [
            {
                "id": "S1",
                "title": "Spec 1",
                "file": "S1.md",
                "blueprints": []
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Create vision.md to avoid inconsistency
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    // Create a spec file with EARS warning (missing keyword)
    fs::write(spec_dir.join("specification.md"), "# S1\n## 2. FUNCTIONAL REQUIREMENTS (EARS)\n- The system shall do something without a keyword.").unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let mut output = Vec::new();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let res = forge_cli::commands::work::orchestrator::run_with_writer(path, &mut output, rx).await;

    // Should NOT fail because it's just a warning
    assert!(res.is_ok());

    let output_str = String::from_utf8(output).unwrap();
    assert!(output_str.contains("[GOVERNOR] [WARNING] EARS syntax warnings detected."));
    assert!(output_str.contains("⚠ Invalid EARS syntax in [2. FUNCTIONAL REQUIREMENTS (EARS)] at forge/registry/specifications/S1/specification.md (line 3): The system shall do something without a keyword."));
}

#[tokio::test]
async fn test_cli_sync_command_removed() {
    use clap::Parser;
    let cli_res = forge_cli::cli::Cli::try_parse_from(["forge", "sync"]);
    assert!(cli_res.is_err());
    assert!(
        cli_res
            .unwrap_err()
            .to_string()
            .contains("unrecognized subcommand 'sync'")
    );
}
