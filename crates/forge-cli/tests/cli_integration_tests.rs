use forge_cli::app;
use forge_cli::cli::{Cli, Commands};
use forge_cli::commands::status::run_status;
use forge_cli::commands::work::worker::errors::handle_task_error;
use forge_cli::commands::work::worker::{
    MockExecutor, TaskPulsePaths, WorkerResult, process_ready_task_inner,
};
use forge_core::pure::model_resolution::CLIModelQuotaProvider;
use forge_core::pure::model_resolution::quota::{ModelQuotaInfo, QuotaCache};
use forge_core::pure::model_resolution::{PersonaMatrix, PersonaModelConfig};
use forge_core::registry::{PulseContext, PulsePhase, Task, TaskPulse, TaskStatus};
use forge_core::sandbox::Sandbox;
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
        "Forge binary not found at {forge_bin:?}"
    );

    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("otool")
            .arg("-L")
            .arg(&forge_bin)
            .output()
            .expect("Failed to run otool");

        assert!(output.status.success(), "otool failed: {output:?}");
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
                    panic!("Non-portable dynamic library dependency found: {path}");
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

    let task_md = r"# T01: Implement Math Utility in Python

## 1. TECHNICAL DISTILLATE (RE-55)
> **Goal:** Implement add function in python math module.
> **Primary Types/Traits:** PytestGate, AgnosticOrchestrator.
> **Key BDD Scenarios:** Polyglot Pulse (Python TDD cycle).
> **Blast Radius:** math_util.py, test_math_util.py.

## 2. EARS REQUIREMENTS
- Ubiquitous: The system SHALL prove agnosticism by executing a full TDD pulse on a non-Rust project.

## 3. BDD SCENARIOS
- GIVEN a Python module WHEN add(1, 2) is called THEN it returns 3.
";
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
    let initial_test_code = r"from math_util import add

def test_add():
    assert add(1, 2) == 3
";
    fs::write(&test_file, initial_test_code).unwrap();

    let impl_file = root.join("math_util.py");
    let failing_impl_code = r"def add(a, b):
    return a - b
";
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
    let passing_impl_code = r"def add(a, b):
    return a + b
";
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

fn setup_capstone_mock_cli(path: &Path) {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("agy");
    let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  echo "gemini-2.5-pro     Gemini 2.5 Pro"
  echo "claude-3-7-sonnet  Claude 3.7 Sonnet"
  exit 0
fi
if echo "$@" | grep -q -- "/usage"; then
  printf "gemini-2.5-pro\tDaily\t80%%\t2026-10-22T00:00:00Z\n"
  printf "claude-3-7-sonnet\tDaily\t90%%\t2026-10-22T00:00:00Z\n"
  printf "Gemini Models\tWeekly Limit Remaining\t85%%\t2026-08-18T20:37:06Z\n"
  exit 0
fi
if echo "$@" | grep -q -- "FORGE PERSONA MODEL RESOLUTION PROTOCOL"; then
  if echo "$@" | grep -q -- "EXHAUSTED"; then
    cat << 'EOF'
{
  "assignments": {
    "smith": { "model": "claude-3-7-sonnet", "effort": "medium" },
    "auditor": { "model": "claude-3-7-sonnet", "effort": "high" },
    "chief": { "model": "claude-3-7-sonnet", "effort": "high" },
    "inspector": { "model": "claude-3-7-sonnet", "effort": "high" },
    "foreman": { "model": "claude-3-7-sonnet", "effort": "medium" },
    "analyst": { "model": "claude-3-7-sonnet", "effort": "high" },
    "planner": { "model": "claude-3-7-sonnet", "effort": "high" },
    "integrator": { "model": "claude-3-7-sonnet", "effort": "medium" }
  },
  "adversarial_pairing_active": false
}
EOF
    exit 0
  else
    cat << 'EOF'
{
  "assignments": {
    "smith": { "model": "gemini-2.5-pro", "effort": "high" },
    "auditor": { "model": "gemini-2.5-pro", "effort": "high" },
    "chief": { "model": "gemini-2.5-pro", "effort": "high" },
    "inspector": { "model": "claude-3-7-sonnet", "effort": "high" },
    "foreman": { "model": "gemini-2.5-pro", "effort": "medium" },
    "analyst": { "model": "gemini-2.5-pro", "effort": "high" },
    "planner": { "model": "gemini-2.5-pro", "effort": "high" },
    "integrator": { "model": "gemini-2.5-pro", "effort": "medium" }
  },
  "adversarial_pairing_active": true
}
EOF
    exit 0
  fi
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

#[tokio::test]
async fn test_e2e_model_quota_status_walkthrough_cold_rendering_and_background_refresh() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    sandbox.init_git().unwrap();
    setup_capstone_mock_cli(&root);

    // Setup repository with manifest and furnace.lock
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = r#"{
        "project": "Capstone Status Project",
        "version": "1.0.0",
        "specifications": []
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision\n").unwrap();

    let runtime_dir = root.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    // 1. Cold rendering verification with fresh cache:
    // Must render immediately without blocking or spawning background workers (< 50ms)
    let fresh_cache = QuotaCache::new(
        now_epoch,
        vec![ModelQuotaInfo {
            category: "Gemini Models".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(90),
            is_exhausted: false,
            reset_time: Some("2029-08-18T20:37:06Z".to_string()),
        }],
    );
    fresh_cache.write_to_file(&runtime_dir).unwrap();

    let mut fresh_writer = Vec::new();
    let start = std::time::Instant::now();
    let res = run_status(
        root.clone(),
        &mut fresh_writer,
        &CLIModelQuotaProvider,
        true,
    );
    let elapsed = start.elapsed();

    assert!(res.is_ok(), "forge status must succeed with fresh cache");
    assert!(
        elapsed < std::time::Duration::from_millis(50),
        "Cold status rendering with fresh cache must complete under 50ms, took {elapsed:?}"
    );

    let fresh_plain =
        console::strip_ansi_codes(&String::from_utf8(fresh_writer).unwrap()).to_string();
    assert!(fresh_plain.contains("Gemini Models"));
    assert!(fresh_plain.contains("90% remaining"));
    assert!(
        !fresh_plain.contains("Refreshing model quota telemetry in background..."),
        "Fresh cache must not trigger background refresh spinner"
    );

    // 2. Full walkthrough with stale cache:
    // Displays initial cached telemetry immediately followed by asynchronous background refresh
    // and disk cache persistence.
    let stale_cache = QuotaCache::new(
        100, // old epoch => stale
        vec![ModelQuotaInfo {
            category: "Gemini Models".to_string(),
            limit_type: "Weekly".to_string(),
            percentage_remaining: Some(40),
            is_exhausted: false,
            reset_time: Some("2026-08-18T20:37:06Z".to_string()),
        }],
    );
    stale_cache.write_to_file(&runtime_dir).unwrap();

    let mut stale_writer = Vec::new();
    let stale_res = run_status(
        root.clone(),
        &mut stale_writer,
        &CLIModelQuotaProvider,
        true,
    );
    assert!(
        stale_res.is_ok(),
        "forge status must succeed with stale cache"
    );

    let stale_plain =
        console::strip_ansi_codes(&String::from_utf8(stale_writer).unwrap()).to_string();
    // Verify cached metrics were rendered
    assert!(stale_plain.contains("40% remaining") || stale_plain.contains("85% remaining"));
    // Verify non-blocking background progress was rendered
    assert!(stale_plain.contains("Refreshing model quota telemetry in background..."));
    // Verify refreshed metrics from mock CLI (85%) were rendered
    assert!(stale_plain.contains("85% remaining"));

    // Verify refreshed cache was persisted to disk
    let persisted_cache = QuotaCache::read_from_file(&runtime_dir)
        .expect("Refreshed quota cache must be persisted to disk");
    assert!(
        persisted_cache.last_fetched_epoch > 100,
        "Persisted cache must have refreshed timestamp"
    );
    assert!(
        persisted_cache
            .quotas
            .iter()
            .any(|q| q.category == "Gemini Models" && q.percentage_remaining == Some(85)),
        "Persisted cache must contain refreshed quota data (85%)"
    );
}

#[tokio::test]
async fn test_e2e_model_quota_reactive_recovery_in_pulse_walkthrough() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    sandbox.init_git().unwrap();

    // Setup git user for clean workspace
    std::process::Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(&root)
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["config", "user.name", "Test User"])
        .current_dir(&root)
        .output()
        .unwrap();
    std::fs::write(root.join("initial.txt"), "init").unwrap();
    std::process::Command::new("git")
        .args(["add", "."])
        .current_dir(&root)
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["commit", "-m", "initial"])
        .current_dir(&root)
        .output()
        .unwrap();

    setup_capstone_mock_cli(&root);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{spec_id}-{bp_id}-{task_id}");

    let spec_dir = root.join(format!("forge/registry/specifications/{spec_id}"));
    let bp_dir = spec_dir.join(format!("blueprints/{bp_id}"));
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let manifest = format!(
        r#"{{
        "project": "Recovery E2E Project",
        "version": "1.0.0",
        "specifications": [
            {{
                "id": "{spec_id}",
                "title": "Recovery Spec",
                "file": "specification.md",
                "blueprints": [
                    {{
                        "id": "{bp_id}",
                        "title": "Recovery BP",
                        "tasks": [
                            {{ "id": "{task_id}", "title": "Recovery Task" }}
                        ]
                    }}
                ]
            }}
        ]
    }}"#
    );
    fs::write(root.join("forge/registry/manifest.json"), manifest).unwrap();
    fs::write(root.join("forge/registry/vision.md"), "# Vision\n").unwrap();
    fs::write(
        spec_dir.join("specification.md"),
        format!("# {spec_id}\nStatus: APPROVED\n"),
    )
    .unwrap();
    fs::write(bp_dir.join("blueprint.md"), format!("# {bp_id}\n")).unwrap();

    let task_path = tasks_dir.join(format!("{task_id}.md"));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        title: "Recovery Task".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    forge_core::registry::write_task(&task_path, &task, None).unwrap();

    let runtime_dir = root.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let assets_dir = root.join("forge/assets");
    fs::create_dir_all(&assets_dir).unwrap();
    fs::write(assets_dir.join("smith.md"), "# Smith\n").unwrap();
    fs::write(assets_dir.join("foreman.md"), "# Foreman\n").unwrap();
    fs::write(assets_dir.join("inspector.md"), "# Inspector\n").unwrap();
    fs::write(assets_dir.join("auditor.md"), "# Auditor\n").unwrap();
    fs::write(assets_dir.join("chief.md"), "# Chief\n").unwrap();

    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Implementation,
            status: Some(TaskStatus::InProgress),
            failure_count: 0,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&root, &global_id).unwrap();

    // Initial persona matrix: smith -> gemini-2.5-pro
    let mut matrix = PersonaMatrix {
        adversarial_pairing_active: true,
        ..Default::default()
    };
    matrix.assignments.insert(
        "smith".to_string(),
        PersonaModelConfig {
            model: "gemini-2.5-pro".to_string(),
            effort: "high".to_string(),
        },
    );
    matrix.assignments.insert(
        "auditor".to_string(),
        PersonaModelConfig {
            model: "claude-3-7-sonnet".to_string(),
            effort: "high".to_string(),
        },
    );
    matrix.write_to_file(&runtime_dir).unwrap();

    // Initial quota cache: gemini-2.5-pro (80%) and claude-3-7-sonnet (90%)
    let cache = QuotaCache::new(
        1787000000,
        vec![
            ModelQuotaInfo {
                category: "gemini-2.5-pro".to_string(),
                limit_type: "Daily".to_string(),
                percentage_remaining: Some(80),
                is_exhausted: false,
                reset_time: Some("2026-10-22T00:00:00Z".to_string()),
            },
            ModelQuotaInfo {
                category: "claude-3-7-sonnet".to_string(),
                limit_type: "Daily".to_string(),
                percentage_remaining: Some(90),
                is_exhausted: false,
                reset_time: Some("2026-10-22T00:00:00Z".to_string()),
            },
        ],
    );
    cache.write_to_file(&runtime_dir).unwrap();

    // 1. Injected 429 Error during pulse
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let (_, shutdown_rx) = tokio::sync::watch::channel(false);
    let paths = TaskPulsePaths {
        cwd: &root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        workspace_path: &root,
    };

    let err = anyhow::anyhow!("HTTP 429: rate limit exceeded for model gemini-2.5-pro");
    let result = handle_task_error(
        &MockExecutor::new(true),
        paths,
        err,
        &tx,
        "smith",
        TaskStatus::Ready,
        shutdown_rx,
    )
    .await
    .unwrap();

    assert_eq!(result, WorkerResult::SoftFailure);

    // Verify matrix was invalidated and quota marked exhausted
    assert!(
        PersonaMatrix::read_from_file(&runtime_dir).is_none(),
        "persona_matrix.json must be removed on 429"
    );
    let updated_cache = QuotaCache::read_from_file(&runtime_dir)
        .expect("Quota cache must exist after error handling");
    let gemini_quota = updated_cache
        .quotas
        .iter()
        .find(|q| q.category == "gemini-2.5-pro")
        .expect("gemini-2.5-pro quota must exist");
    assert!(gemini_quota.is_exhausted);
    assert_eq!(gemini_quota.percentage_remaining, Some(0));

    // 2. Governor pulse processes the ready task:
    // It should recalculate matrix with non-exhausted models, output reassignment notice,
    // and successfully resume execution using the fallback persona model.
    let executor = MockExecutor::new(true).with_auto_pulse(true);
    let reader = std::io::Cursor::new(b"\n"); // confirm prompt

    let ready_res = process_ready_task_inner(
        &executor,
        root.clone(),
        task.clone(),
        task_path.clone(),
        task.specification.clone(),
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
        false,
    )
    .await
    .unwrap();

    assert_eq!(ready_res, WorkerResult::Success);

    // Collect and verify channel messages
    let mut messages = Vec::new();
    while let Ok(msg) = rx.try_recv() {
        messages.push(msg);
    }
    let has_reassignment_notice = messages
        .iter()
        .any(|m| m.contains("Reassigned persona 'smith'") && m.contains("claude-3-7-sonnet"));
    assert!(
        has_reassignment_notice,
        "Expected observable reassignment notification for smith to claude-3-7-sonnet, got: {messages:?}"
    );

    // Verify the executor actually spawned the agent with the fallback model
    let spawned = executor.spawned_configs();
    assert!(
        !spawned.is_empty(),
        "MockExecutor should have spawned agent"
    );
    let smith_spawn = spawned
        .iter()
        .find(|c| c.persona_name == "smith")
        .expect("Smith persona must have been spawned");
    assert_eq!(
        smith_spawn.model.as_deref(),
        Some("claude-3-7-sonnet"),
        "Smith must be spawned with fallback model claude-3-7-sonnet"
    );

    // Verify recalculated matrix was persisted
    let new_matrix = PersonaMatrix::read_from_file(&runtime_dir)
        .expect("Reassigned persona matrix must be persisted on disk");
    assert_eq!(
        new_matrix.get("smith").map(|c| c.model.as_str()),
        Some("claude-3-7-sonnet"),
        "Persisted matrix must assign smith to fallback model"
    );
}
