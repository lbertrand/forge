use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncReport, SyncTool};
use anyhow::Result;
use std::fs;

#[test]
fn test_sync_completed_task_status() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";

    let spec_dir = reg_dir.join("specifications").join(spec_id);
    let bp_dir = spec_dir.join("blueprints").join(bp_id);
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    // Create manifest
    let manifest = serde_json::json!({
        "project": "test",
        "version": "0.1.0",
        "specifications": [
            {
                "id": spec_id,
                "title": "Spec 1",
                "blueprints": [
                    {
                        "id": bp_id,
                        "title": "BP 1",
                        "tasks": [
                            { "id": task_id, "title": "Task 1", "status": "COMPLETED" }
                        ]
                    }
                ]
            }
        ]
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(spec_dir.join("specification.md"), "# Spec").unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# Blueprint").unwrap();

    // Create task file
    let task_json = serde_json::json!({
        "id": task_id,
        "blueprint": bp_id,
        "specification": spec_id,
        "title": "Task 1",
        "status": "COMPLETED",
        "ears_requirements": ["Ubiquitous: The system shall work."]
    });
    fs::write(
        tasks_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&task_json)?,
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    if !report.is_empty() {
        println!("Report: {:?}", report);
        println!("Report string: {}", report);
    }
    assert!(report.is_empty());

    Ok(())
}

#[test]
fn test_sync_report_display_empty() {
    let report = SyncReport::default();
    let s = format!("{}", report);
    assert!(s.contains("✔ Registry consistency audit PASSED."));
}

#[test]
fn test_sync_report_display_with_inconsistencies() {
    let report = SyncReport {
        inconsistencies: vec![Inconsistency::MissingVision],
        ears_warnings: Vec::new(),
    };
    let s = format!("{}", report);
    assert!(s.contains("✖ Audit failed with 1 inconsistencies found."));
}

#[test]
fn test_sync_corrupted_spec_and_blueprint() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let spec_id = "S0001";
    let bp_id = "B001";

    let spec_dir = reg_dir.join("specifications").join(spec_id);
    let bp_dir = spec_dir.join("blueprints").join(bp_id);
    fs::create_dir_all(bp_dir.join("tasks")).unwrap();

    // Create manifest
    let manifest = serde_json::json!({
        "project": "test",
        "version": "0.1.0",
        "specifications": [
            {
                "id": spec_id,
                "title": "Spec 1",
                "blueprints": [
                    {
                        "id": bp_id,
                        "title": "BP 1",
                        "tasks": []
                    }
                ]
            }
        ]
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    // Corrupted spec (invalid EARS or something that causes validator to fail if we can trigger it)
    // Actually, SpecificationValidator::validate_markdown returns Err if something fundamental is wrong.
    // Let's try to make it fail by making it unreadable? No, that might be hard.
    // How about invalid UTF-8?
    use std::io::Write;
    {
        let mut file = fs::File::create(spec_dir.join("specification.md"))?;
        file.write_all(&[0xff, 0xff, 0xff])?;
    }
    {
        let mut file = fs::File::create(bp_dir.join("blueprint.md"))?;
        file.write_all(&[0xff, 0xff, 0xff])?;
    }

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;

    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedSpecification { .. }))
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedBlueprint { .. }))
    );

    Ok(())
}
