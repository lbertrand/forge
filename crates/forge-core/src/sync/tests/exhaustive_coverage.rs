use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncReport, SyncTool};
use anyhow::Result;
use std::fs;

#[test]
fn test_exhaustive_inconsistency_display() {
    let variants = vec![
        Inconsistency::MissingVision,
        Inconsistency::MissingSpecification {
            specification_id: "S0001".to_string(),
        },
        Inconsistency::CorruptedSpecification {
            specification_id: "S0001".to_string(),
            error: "fail".to_string(),
        },
        Inconsistency::MissingBlueprint {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
        },
        Inconsistency::CorruptedBlueprint {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            error: "fail".to_string(),
        },
        Inconsistency::MissingTask {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
        },
        Inconsistency::CorruptedTask {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
            error: "fail".to_string(),
        },
        Inconsistency::CorruptedManifest {
            error: "fail".to_string(),
        },
        Inconsistency::CorruptedVision {
            error: "fail".to_string(),
        },
        Inconsistency::UntrackedTask {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
        },
        Inconsistency::DanglingDependency {
            task_id: "T02".to_string(),
            dep_id: "T01".to_string(),
        },
        Inconsistency::SelfReference {
            task_id: "T01".to_string(),
        },
        Inconsistency::DanglingBlock {
            task_id: "T01".to_string(),
            blocked_id: "T02".to_string(),
        },
    ];

    for variant in variants {
        let s = format!("{}", variant);
        assert!(!s.is_empty());
    }
}

#[test]
fn test_sync_report_display_with_warnings() {
    let report = SyncReport {
        inconsistencies: vec![Inconsistency::MissingVision],
        ears_warnings: vec!["Invalid EARS syntax".to_string()],
    };
    let s = format!("{}", report);
    assert!(s.contains("EARS Syntax Compliance Report:"));
    assert!(s.contains("Invalid EARS syntax"));
}

#[test]
fn test_sync_vision_corrupted() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir)?;

    // Create a directory named vision.md to cause a read error
    fs::create_dir(reg_dir.join("vision.md"))?;

    let sync_tool = SyncTool::new(&root);
    let mut val_report = crate::validator::ValidationReport::default();
    let inconsistencies = sync_tool.sync_vision(&mut val_report);

    assert!(
        inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedVision { .. }))
    );
    Ok(())
}

#[test]
fn test_sync_new_no_root() {
    let sandbox = Sandbox::new();
    // Use a path that is NOT a forge root and has no parent that is a forge root
    let root = sandbox.path().join("some/random/path");
    fs::create_dir_all(&root).unwrap();

    let sync_tool = SyncTool::new(&root);
    assert_eq!(sync_tool.project_root, root);
}

#[test]
fn test_sync_blueprint_unreadable_tasks_dir() -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let sandbox = Sandbox::new();
        let root = sandbox.path();
        let bp_dir = root.join("forge/registry/specifications/S0001/blueprints/B001");
        let tasks_dir = bp_dir.join("tasks");
        fs::create_dir_all(&tasks_dir)?;
        fs::write(bp_dir.join("blueprint.md"), "# B001")?;

        // Make it unreadable
        let mut perms = fs::metadata(&tasks_dir)?.permissions();
        perms.set_mode(0o000);
        fs::set_permissions(&tasks_dir, perms)?;

        let sync_tool = SyncTool::new(&root);
        let mut report = crate::validator::ValidationReport::default();
        let res = sync_tool.sync_blueprint("S0001", "B001", &mut report);

        // Restore permissions so sandbox can clean up
        let mut perms = fs::metadata(&tasks_dir)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&tasks_dir, perms)?;

        assert!(
            res.inconsistencies
                .iter()
                .any(|i| matches!(i, Inconsistency::CorruptedBlueprint { .. }))
        );
    }
    Ok(())
}

#[test]
fn test_sync_blueprint_corrupted_task_discovery() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let bp_dir = root.join("forge/registry/specifications/S0001/blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir)?;
    fs::write(bp_dir.join("blueprint.md"), "# B001")?;

    // Create a file that fails read_task (e.g. invalid content)
    fs::write(tasks_dir.join("T01.md"), "{ invalid }")?;

    let sync_tool = SyncTool::new(&root);
    let mut report = crate::validator::ValidationReport::default();
    let res = sync_tool.sync_blueprint("S0001", "B001", &mut report);

    assert!(
        res.inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedTask { .. }))
    );
    Ok(())
}

#[test]
fn test_sync_blueprint_validation_failure() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let bp_dir = root.join("forge/registry/specifications/S0001/blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir)?;
    fs::write(bp_dir.join("blueprint.md"), "# B001")?;

    // Empty file triggers read_task error (Missing ID and Title)
    let task_md = "";
    fs::write(tasks_dir.join("T01.md"), task_md)?;

    let sync_tool = SyncTool::new(&root);
    let mut report = crate::validator::ValidationReport::default();
    let res = sync_tool.sync_blueprint("S0001", "B001", &mut report);

    assert!(
        res.inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedTask { .. }))
    );
    Ok(())
}

#[test]
fn test_sync_cross_blueprint_dependency_unambiguous() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(reg_dir.join("specifications/S0001/blueprints/B001/tasks"))?;
    fs::create_dir_all(reg_dir.join("specifications/S0001/blueprints/B002/tasks"))?;

    fs::write(reg_dir.join("vision.md"), "# Vision")?;
    fs::write(
        reg_dir.join("specifications/S0001/specification.md"),
        "# S0001",
    )?;
    fs::write(
        reg_dir.join("specifications/S0001/blueprints/B001/blueprint.md"),
        "# B001",
    )?;
    fs::write(
        reg_dir.join("specifications/S0001/blueprints/B002/blueprint.md"),
        "# B002",
    )?;

    let task1 = crate::registry::Task {
        id: "T01".to_string(),
        title: "Task 1".to_string(),
        specification: "S0001".to_string(),
        blueprint: "B001".to_string(),
        depends_on: vec!["T02".to_string()], // Cross-blueprint dependency using short ID
        ears_requirements: vec!["Ubiquitous: The system shall work.".to_string()],
        ..Default::default()
    };
    let task2 = crate::registry::Task {
        id: "T02".to_string(),
        title: "Task 2".to_string(),
        specification: "S0001".to_string(),
        blueprint: "B002".to_string(),
        ears_requirements: vec!["Ubiquitous: The system shall work.".to_string()],
        ..Default::default()
    };

    fs::write(
        reg_dir.join("specifications/S0001/blueprints/B001/tasks/T01.md"),
        task1.to_markdown(),
    )?;
    fs::write(
        reg_dir.join("specifications/S0001/blueprints/B002/tasks/T02.md"),
        task2.to_markdown(),
    )?;

    let manifest = serde_json::json!({
        "project": "test",
        "version": "0.1.0",
        "specifications": [{
            "id": "S0001",
            "title": "Spec 1",
            "blueprints": [
                { "id": "B001", "title": "BP 1", "tasks": [{ "id": "T01", "title": "Task 1" }] },
                { "id": "B002", "title": "BP 2", "tasks": [{ "id": "T02", "title": "Task 2" }] }
            ]
        }]
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )?;

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;

    assert!(
        report.inconsistencies.is_empty(),
        "Should resolve cross-blueprint dependency. Errors: {:?}",
        report.inconsistencies
    );
    Ok(())
}

#[test]
fn test_sync_referential_integrity_failures() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(reg_dir.join("specifications/S0001/blueprints/B001/tasks"))?;

    fs::write(reg_dir.join("vision.md"), "# Vision")?;
    fs::write(
        reg_dir.join("specifications/S0001/specification.md"),
        "# S0001",
    )?;
    fs::write(
        reg_dir.join("specifications/S0001/blueprints/B001/blueprint.md"),
        "# B001",
    )?;

    let task1 = crate::registry::Task {
        id: "T01".to_string(),
        title: "Task 1".to_string(),
        specification: "S0001".to_string(),
        blueprint: "B001".to_string(),
        depends_on: vec!["MISSING".to_string()],
        blocks: vec!["T01".to_string(), "MISSING_BLOCK".to_string()],
        ears_requirements: vec!["Ubiquitous: The system shall work.".to_string()],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S0001/blueprints/B001/tasks/T01.md"),
        task1.to_markdown(),
    )?;

    let manifest = serde_json::json!({
        "project": "test",
        "version": "0.1.0",
        "specifications": [{
            "id": "S0001",
            "title": "Spec 1",
            "blueprints": [
                { "id": "B001", "title": "BP 1", "tasks": [{ "id": "T01", "title": "Task 1" }] }
            ]
        }]
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )?;

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;

    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::DanglingDependency { .. }))
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::SelfReference { .. }))
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::DanglingBlock { .. }))
    );
    Ok(())
}
