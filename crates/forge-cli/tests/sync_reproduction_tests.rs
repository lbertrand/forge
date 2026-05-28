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
async fn test_reproduce_subdirectory_discovery_bug() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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
    fs::write(
        tasks_dir.join("T1.json"),
        r#"{"id": "T1", "title": "T1", "depends_on": [], "ears_requirements": []}"#,
    )
    .unwrap();

    // 2. Run from a subdirectory
    let sub_dir = root.join("some/other/dir");
    fs::create_dir_all(&sub_dir).unwrap();

    // Mock furnace lock at root
    let runtime_dir = root.join("forge/_runtime");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

    let cli = Cli {
        command: Commands::Status,
    };

    // This should work if it discovers the root correctly.
    let res = app::run_internal(cli, mock_check_success, sub_dir).await;
    assert!(
        res.is_ok(),
        "Should succeed now that root discovery is fixed: {:?}",
        res.err()
    );
}

#[tokio::test]
async fn test_reproduce_cross_blueprint_dependency_bug() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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

    // Run status - it should recognize T2 across blueprints
    let sync_tool = forge_core::sync::SyncTool::new(&root);
    let report = sync_tool.sync().expect("Sync should succeed");

    assert!(
        report.inconsistencies.is_empty(),
        "Cross-blueprint dependency should be resolved. Found: {:?}",
        report.inconsistencies
    );
}

#[tokio::test]
async fn test_reproduce_missing_spec_file_hidden_bug() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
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
    let _guard = SERIAL_TEST.lock().await.unwrap();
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
