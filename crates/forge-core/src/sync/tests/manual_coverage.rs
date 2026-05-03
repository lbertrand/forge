use crate::registry::{
    BlueprintEntry, Manifest, SpecificationEntry, Task, manifest::TaskEntry, write_manifest,
};
use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncReport, SyncTool};
use anyhow::Result;
use std::fs;

#[test]
fn test_sync_report_display_full() {
    let mut report = SyncReport::default();
    report.inconsistencies.push(Inconsistency::MissingVision);
    report
        .ears_warnings
        .push("Invalid EARS requirement".to_string());

    let s = format!("{}", report);
    assert!(s.contains("Initiating Facility Synchronization Audit..."));
    assert!(s.contains("MISSING_FILE: Product Vision"));
    assert!(s.contains("EARS Syntax Compliance Report:"));
    assert!(s.contains("Invalid EARS requirement"));
    assert!(s.contains("✖ Audit failed with 1 inconsistencies found."));
}

#[test]
fn test_sync_all_inconsistency_variants_display() {
    let variants = vec![
        Inconsistency::MissingVision,
        Inconsistency::MissingSpecification {
            specification_id: "S1".to_string(),
        },
        Inconsistency::CorruptedSpecification {
            specification_id: "S1".to_string(),
            error: "err".to_string(),
        },
        Inconsistency::MissingBlueprint {
            specification_id: "S1".to_string(),
            blueprint_id: "B1".to_string(),
        },
        Inconsistency::CorruptedBlueprint {
            specification_id: "S1".to_string(),
            blueprint_id: "B1".to_string(),
            error: "err".to_string(),
        },
        Inconsistency::MissingTask {
            specification_id: "S1".to_string(),
            blueprint_id: "B1".to_string(),
            task_id: "T1".to_string(),
        },
        Inconsistency::CorruptedTask {
            specification_id: "S1".to_string(),
            blueprint_id: "B1".to_string(),
            task_id: "T1".to_string(),
            error: "err".to_string(),
        },
        Inconsistency::CorruptedManifest {
            error: "err".to_string(),
        },
        Inconsistency::CorruptedVision {
            error: "err".to_string(),
        },
        Inconsistency::UntrackedTask {
            specification_id: "S1".to_string(),
            blueprint_id: "B1".to_string(),
            task_id: "T1".to_string(),
        },
        Inconsistency::DanglingDependency {
            task_id: "T1".to_string(),
            dep_id: "D1".to_string(),
        },
        Inconsistency::SelfReference {
            task_id: "T1".to_string(),
        },
        Inconsistency::DanglingBlock {
            task_id: "T1".to_string(),
            blocked_id: "B2".to_string(),
        },
    ];

    for variant in variants {
        let s = format!("{}", variant);
        assert!(!s.is_empty());
    }
}

#[test]
fn test_sync_tool_sync_complex_success() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks"))?;

    fs::write(reg_dir.join("vision.md"), "# Vision")?;
    fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1")?;
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
        "# B1",
    )?;

    let task = Task {
        id: "T1".to_string(),
        specification: "S1".to_string(),
        blueprint: "B1".to_string(),
        depends_on: vec!["S1-B1-T1-NON-EXISTENT".to_string()], // Should fail
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md"),
        task.to_markdown(),
    )?;

    let manifest = Manifest {
        project: "test".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    title: "T1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&reg_dir.join("manifest.json"), &manifest)?;

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;

    assert!(!report.inconsistencies.is_empty());
    Ok(())
}
