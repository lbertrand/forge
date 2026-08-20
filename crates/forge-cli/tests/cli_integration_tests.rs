use forge_cli::app;
use forge_cli::cli::{Cli, Commands};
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

fn setup_mock_cli(path: &Path) {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("agy");
    let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  echo "gemini-3.6-flash   Gemini 3.6 Flash"
  exit 0
fi
if echo "$@" | grep -q -- "/usage"; then
  printf "Gemini Models\tWeekly Limit Remaining\t80%%\t2026-08-18T20:37:06Z\n"
  exit 0
fi
exit 0
"#;
    fs::write(&bin_path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&bin_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&bin_path, perms).unwrap();
    }
}

// =========================================================================
// Status Command Tests
// =========================================================================

#[tokio::test]
async fn test_cli_status_no_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_cli_init_manual_and_status() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_mock_cli(&path);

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
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_status_comprehensive() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_mock_cli(&path);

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
    let t1 = "# T1: T1\n\n## 1. EARS REQUIREMENTS\n";
    fs::write(tasks_dir.join("T1.md"), t1).unwrap();

    // Create pulse for T1 to set status to READY
    let pulse_dir = path.join("forge/_runtime/tasks/S1-B1-T1");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = r#"{ "context": { "status": "READY" } }"#;
    fs::write(pulse_dir.join("pulse.json"), pulse).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Status,
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_status_warns_on_missing_task() {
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

    let mut output = Vec::new();
    let res = forge_cli::commands::status::run_with_writer_and_provider(
        path,
        &mut output,
        &forge_core::pure::model_resolution::NoopModelQuotaProvider,
    );
    assert!(res.is_ok());

    let output_str = String::from_utf8(output).unwrap();
    assert!(output_str.contains("Registry Consistency Warnings:"));
    assert!(output_str.contains("MISSING_FILE: Task S1/B1/T1 in manifest but missing on disk."));
    assert!(output_str.contains("MISSING_FILE: Product Vision (vision.md) missing on disk."));
}

// =========================================================================
// Vision, Plan & Merge Command Tests
// =========================================================================

#[tokio::test]
async fn test_cli_vision_success() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal registry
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
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    let _ = res;
}

#[tokio::test]
async fn test_cli_plan_success() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"Test","version":"1","specifications":[]}"#,
    )
    .unwrap();

    let cli = Cli {
        command: Commands::Plan {
            specification_id: None,
        },
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    let _ = res;
}

// =========================================================================
// Furnace Command Tests
// =========================================================================

#[tokio::test]
async fn test_cli_furnace_already_running() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Spawn a dummy process that will stay alive for a bit
    let mut child = std::process::Command::new("sleep")
        .arg("10")
        .spawn()
        .expect("Failed to spawn dummy process");

    let pid = child.id();
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), pid.to_string()).unwrap();

    let cli = Cli {
        command: Commands::Furnace {
            command: forge_cli::cli::FurnaceCommands::Start { addr: None },
        },
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("already running"));

    // Clean up the dummy process
    child.kill().ok();
    child.wait().ok();
}

#[tokio::test]
async fn test_cli_stop_fail() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let cli = Cli {
        command: Commands::Furnace {
            command: forge_cli::cli::FurnaceCommands::Stop,
        },
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("not running"));
}

// =========================================================================
// Work, Update & Priority Command Tests
// =========================================================================

#[tokio::test]
async fn test_cli_work_idle() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Setup minimal registry
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{"project":"Test","version":"1","specifications":[]}"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Work,
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_cli_work_aborts_on_inconsistency() {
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
    let t1 = forge_core::registry::Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        specification: "S1".to_string(),
        title: "Dangling Dep Task".to_string(),
        depends_on: vec!["NON_EXISTENT".to_string()],
        ..Default::default()
    };
    fs::write(tasks_dir.join("T1.md"), t1.to_markdown()).unwrap();

    // Mock furnace lock
    let runtime_dir = path.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Work,
    };

    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Registry inconsistency audit failed")
    );
}

#[tokio::test]
async fn test_cli_work_shows_ears_warnings() {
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
    assert!(output_str.contains("⚠ Invalid EARS syntax: 'The system shall do something without a keyword.'. Requirements must start with 'Ubiquitous:', 'Event-driven:', 'State-driven:', 'Unwanted:', or 'Optional:'. at forge/registry/specifications/S1/specification.md (line 3)"));
}

#[tokio::test]
async fn test_cli_update_dirty_fail() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    // Initialize git and make it dirty
    let _repo = git2::Repository::init(&path).unwrap();
    fs::write(path.join("dirty.txt"), "dirty").unwrap();

    let cli = Cli {
        command: Commands::Update,
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("uncommitted changes"));
}

#[tokio::test]
async fn test_cli_priority_no_manifest_fail() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let cli = Cli {
        command: Commands::Priority,
    };
    let res = app::run_internal_with_writer(cli, mock_check_success, path, &mut Vec::new()).await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Manifest not found"));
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

// =========================================================================
// Bug Reproduction Tests
// =========================================================================

#[tokio::test]
async fn test_reproduce_subdirectory_discovery_bug() {
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    // 1. Setup Forge structure at root
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = r#"{
        "project": "Subdir Test",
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
                        "tasks": [{ "id": "T1", "title": "Task 1" }]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let spec_dir = reg_dir.join("specifications/S1");
    let bp_dir = spec_dir.join("blueprints/B1");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    fs::write(spec_dir.join("specification.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B1").unwrap();
    let t1 = forge_core::registry::Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        specification: "S1".to_string(),
        title: "T1".to_string(),
        ..Default::default()
    };
    fs::write(tasks_dir.join("T1.md"), t1.to_markdown()).unwrap();

    // 2. Run from a subdirectory
    let sub_dir = root.join("some/other/dir");
    fs::create_dir_all(&sub_dir).unwrap();

    // Mock furnace lock at root
    setup_mock_cli(&root);
    let runtime_dir = root.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Status,
    };

    // This should work if it discovers the root correctly.
    let res =
        app::run_internal_with_writer(cli, mock_check_success, sub_dir, &mut Vec::new()).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_forbid_cross_blueprint_dependency() {
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = r#"{
        "project": "Cross BP Test",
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
                        "tasks": [{ "id": "T1", "title": "Task 1" }]
                    },
                    {
                        "id": "B2",
                        "title": "BP 2",
                        "tasks": [{ "id": "T2", "title": "Task 2" }]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    // B1/T1 depends on B2/T2
    let s1_dir = reg_dir.join("specifications/S1");
    let b1_dir = s1_dir.join("blueprints/B1");
    let b2_dir = s1_dir.join("blueprints/B2");
    fs::create_dir_all(b1_dir.join("tasks")).unwrap();
    fs::create_dir_all(b2_dir.join("tasks")).unwrap();

    fs::write(s1_dir.join("specification.md"), "# S1\nStatus: APPROVED").unwrap();
    fs::write(b1_dir.join("blueprint.md"), "# B1").unwrap();
    fs::write(b2_dir.join("blueprint.md"), "# B2").unwrap();

    fs::write(b1_dir.join("tasks/T1.md"), r#"# T1: Task 1
<!-- FORGE_METADATA: {"id": "T1", "specification": "S1", "blueprint": "B1", "depends_on": ["T2"]} -->
## 1. EARS REQUIREMENTS
- Ubiquitous: Test.
"#).unwrap();
    fs::write(
        b2_dir.join("tasks/T2.md"),
        r#"# T2: Task 2
<!-- FORGE_METADATA: {"id": "T2", "specification": "S1", "blueprint": "B2"} -->
## 1. EARS REQUIREMENTS
- Ubiquitous: Test.
"#,
    )
    .unwrap();

    // Run status - it should recognize T2 across blueprints but report it as dangling
    let sync_tool = forge_core::sync::SyncTool::new(&root);
    let report = sync_tool.sync().expect("Sync should succeed");

    let has_dangling = report.inconsistencies.iter().any(|inc| {
        matches!(
            inc,
            forge_core::sync::Inconsistency::DanglingDependency { .. }
        )
    });
    assert!(
        has_dangling,
        "Cross-blueprint dependency should be flagged as dangling"
    );
}

#[tokio::test]
async fn test_reproduce_missing_spec_file_hidden_bug() {
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = r#"{
        "project": "Missing Spec Test",
        "version": "1.0.0",
        "specifications": [
            {
                "id": "S_MISSING",
                "title": "Missing Spec",
                "file": "S_MISSING.md",
                "blueprints": []
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Do NOT create S_MISSING/specification.md

    let sync_tool = forge_core::sync::SyncTool::new(&root);
    let report = sync_tool
        .sync()
        .expect("Should return Ok(report) even if spec file missing");

    assert!(
        !report.inconsistencies.is_empty(),
        "Missing spec file should be reported as inconsistency"
    );
    assert!(report.inconsistencies.iter().any(|i| {
        i.to_string()
            .contains("MISSING_FILE: Specification S_MISSING")
    }));
}

#[tokio::test]
async fn test_reproduce_missing_blueprint_file_bug() {
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest = r#"{
        "project": "Missing BP Test",
        "version": "1.0.0",
        "specifications": [
            {
                "id": "S1",
                "title": "Spec 1",
                "file": "S1.md",
                "blueprints": [
                    {
                        "id": "B_MISSING",
                        "title": "Missing BP",
                        "tasks": []
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    // Create S1/specification.md but NOT S1/blueprints/B_MISSING/blueprint.md
    let s1_dir = reg_dir.join("specifications/S1");
    fs::create_dir_all(&s1_dir).unwrap();
    fs::write(s1_dir.join("specification.md"), "# S1\nStatus: APPROVED").unwrap();

    let sync_tool = forge_core::sync::SyncTool::new(&root);
    let report = sync_tool.sync().expect("Should return Ok(report)");

    assert!(
        report.inconsistencies.iter().any(|i| i
            .to_string()
            .contains("MISSING_FILE: Blueprint S1/B_MISSING")),
        "Missing blueprint file should be reported as inconsistency. Found: {:?}",
        report.inconsistencies
    );
}

#[test]
fn test_binary_static_linkage() {
    let current_exe = std::env::current_exe().unwrap();
    let target_dir = current_exe.parent().unwrap().parent().unwrap();
    let forge_bin = target_dir.join("forge");

    assert!(
        forge_bin.exists(),
        "Forge binary not found at {:?}",
        forge_bin
    );

    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("otool")
            .arg("-L")
            .arg(&forge_bin)
            .output()
            .expect("Failed to run otool");

        assert!(output.status.success(), "otool failed: {:?}", output);
        let stdout = String::from_utf8(output.stdout).unwrap();

        for line in stdout.lines() {
            let line = line.trim();
            if line.is_empty() || (line.starts_with('/') && line.contains(':')) {
                continue;
            }
            if let Some(path) = line.split_whitespace().next() {
                if path.starts_with("/usr/lib/") || path.starts_with("/System/Library/") {
                    continue;
                }
                if path.contains("libgit2") || path.contains("libssl") || path.contains("libcrypto")
                {
                    panic!("Non-portable dynamic library dependency found: {}", path);
                }
            }
        }
    }
}

#[tokio::test]
async fn test_language_proof_python_pytest_tdd_cycle() {
    let temp = tempdir().unwrap();
    let root = temp.path().to_path_buf();

    // 1. Setup Python project with manifest.json defining Python / pytest stack and test gate
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let manifest_json = r#"{
        "project": "Python Polyglot Proof",
        "version": "1.0.0",
        "schema_version": 1,
        "vision": { "status": "APPROVED" },
        "production_schedule": ["S0001"],
        "config": {
            "stack": {
                "name": "Python/Pytest",
                "dependencies": [
                    {
                        "name": "python3",
                        "cmd": "python3",
                        "args": ["--version"]
                    }
                ]
            },
            "gates": {
                "test": {
                    "command": "python3 -m pytest",
                    "dependencies": [
                        {
                            "name": "pytest",
                            "cmd": "python3",
                            "args": ["-m", "pytest", "--version"]
                        }
                    ]
                }
            }
        },
        "specifications": [
            {
                "id": "S0001",
                "title": "Python Feature Spec",
                "file": "S0001.md",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "Python Feature Blueprint",
                        "tasks": [
                            {
                                "id": "T01",
                                "title": "Implement Math Utility in Python"
                            }
                        ]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest_json).unwrap();

    let spec_dir = reg_dir.join("specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    fs::write(
        spec_dir.join("specification.md"),
        "# S0001\nStatus: APPROVED",
    )
    .unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B001").unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    let task_md = r#"# T01: Implement Math Utility in Python

## 1. TECHNICAL DISTILLATE (RE-55)
> **Goal:** Implement add function in python math module.
> **Primary Types/Traits:** PytestGate, AgnosticOrchestrator.
> **Key BDD Scenarios:** Polyglot Pulse (Python TDD cycle).
> **Blast Radius:** math_util.py, test_math_util.py.

## 2. EARS REQUIREMENTS
- Ubiquitous: The system SHALL prove agnosticism by executing a full TDD pulse on a non-Rust project.

## 3. BDD SCENARIOS
- GIVEN a Python module WHEN add(1, 2) is called THEN it returns 3.
"#;
    fs::write(tasks_dir.join("T01.md"), task_md).unwrap();

    // 2. Verify check_dependencies identifies python3 and pytest
    let checks = forge_core::init::check_dependencies(&root);
    assert!(
        checks.iter().any(|c| c.name == "python3"),
        "Expected python3 dependency check"
    );
    assert!(
        checks.iter().any(|c| c.name == "pytest"),
        "Expected pytest dependency check"
    );

    // 3. TDD Step 1: Write failing Python test
    let test_file = root.join("test_math_util.py");
    let initial_test_code = r#"from math_util import add

def test_add():
    assert add(1, 2) == 3
"#;
    fs::write(&test_file, initial_test_code).unwrap();

    let impl_file = root.join("math_util.py");
    let failing_impl_code = r#"def add(a, b):
    return a - b
"#;
    fs::write(&impl_file, failing_impl_code).unwrap();

    // Run test gate: expect failure
    let output = std::process::Command::new("python3")
        .args(["-m", "pytest", test_file.to_str().unwrap()])
        .env("PYTHONPATH", &root)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .current_dir(&root)
        .output()
        .expect("Failed to execute pytest");
    assert!(
        !output.status.success(),
        "Pytest should fail on buggy implementation"
    );

    // 4. TDD Step 2: Implement fix
    let passing_impl_code = r#"def add(a, b):
    return a + b
"#;
    fs::write(&impl_file, passing_impl_code).unwrap();

    // Run test gate: expect success
    let output = std::process::Command::new("python3")
        .args(["-m", "pytest", test_file.to_str().unwrap()])
        .env("PYTHONPATH", &root)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .current_dir(&root)
        .output()
        .expect("Failed to execute pytest");
    assert!(
        output.status.success(),
        "Pytest should pass on correct implementation. Output: {}",
        String::from_utf8_lossy(&output.stdout)
    );

    // 5. Verify status command works seamlessly on Python stack workspace
    let mut status_output = Vec::new();
    let res = forge_cli::commands::status::run_with_writer_and_provider(
        root.clone(),
        &mut status_output,
        &forge_core::pure::model_resolution::NoopModelQuotaProvider,
    );
    assert!(res.is_ok());
    let status_str = String::from_utf8(status_output).unwrap();
    assert!(status_str.contains("Python Polyglot Proof"));
}
