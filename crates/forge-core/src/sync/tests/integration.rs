use crate::pure::task_machine::SpecificationStatus;
use crate::registry::{
    BlueprintEntry, BlueprintStatus, Manifest, SpecificationEntry, Task, TaskStatus,
    write_manifest, write_task,
};
use crate::sandbox::Sandbox;
use crate::sync::SyncTool;
use anyhow::Result;

#[test]
fn test_sync_hierarchical_model() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "With Blueprint".to_string(),
            status: Some(SpecificationStatus::Approved),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let spec_dir = project_root.join("forge/registry/specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    std::fs::create_dir_all(&tasks_dir)?;

    let mut task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };
    task.status = TaskStatus::Completed;
    write_task(&tasks_dir.join("T01.json"), &task, None)?;

    // Write TaskPulse to ensure status is correctly picked up (RE-2.4, RE-2.9)
    let mut context = crate::registry::PulseContext::default();
    context.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Completed)?);
    let pulse = crate::registry::TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&project_root, "S0001-B001-T01")?;

    std::fs::write(spec_dir.join("specification.md"), "# S0001")?;
    std::fs::write(bp_dir.join("blueprint.md"), "# B001")?;

    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    let updated = crate::registry::read_manifest(&manifest_path)?;
    let s1 = &updated.specifications[0];
    let b1 = &s1.blueprints[0];

    // Blueprint status should be Verified because all tasks are Completed
    assert_eq!(b1.compute_status(), BlueprintStatus::Verified);
    // Task ledger should be populated in manifest
    assert_eq!(b1.tasks.len(), 1);
    assert_eq!(b1.tasks[0].id, "T01");
    assert_eq!(b1.tasks[0].status, TaskStatus::Completed);

    Ok(())
}

#[test]
fn test_sync_unsanitary_workspace() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .arg("init")
        .status()?;

    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["config", "user.email", "test@example.com"])
        .status()?;
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["config", "user.name", "Test User"])
        .status()?;

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;
    write_manifest(&manifest_path, &Manifest::default())?;

    std::fs::write(project_root.join("dirty.txt"), "dirty")?;
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["add", "dirty.txt"])
        .status()?;
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["commit", "-m", "initial"])
        .status()?;

    std::fs::write(project_root.join("dirty.txt"), "modified")?;

    let sync_tool = SyncTool::new(&project_root);
    let res = sync_tool.sync();
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Workspace is not clean")
    );

    Ok(())
}

#[test]
fn test_sync_prunes_archives() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;

    let mut manifest = Manifest::default();
    manifest.config.retention = Some(crate::registry::RetentionPolicy {
        archive_retention_days: 1,
    });
    write_manifest(&manifest_dir.join("manifest.json"), &manifest)?;

    let archive_dir =
        project_root.join("forge/archives/specifications/S0001/blueprints/B001/tasks/T01");
    std::fs::create_dir_all(&archive_dir)?;
    let old_log = archive_dir.join("audit.log");
    std::fs::write(&old_log, "old")?;

    let _ = std::process::Command::new("touch")
        .arg("-t")
        .arg("200001010000")
        .arg(&old_log)
        .status()?;

    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;

    assert!(!old_log.exists(), "Old log should be pruned during sync");

    Ok(())
}

#[test]
fn test_sync_prunes_production_schedule() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        production_schedule: Some(vec!["ACTIVE".to_string(), "INACTIVE".to_string()]),
        specifications: vec![
            SpecificationEntry {
                id: "ACTIVE".to_string(),
                status: Some(SpecificationStatus::Approved),
                blueprints: vec![BlueprintEntry {
                    status: Some(crate::registry::BlueprintStatus::Approved),
                    ..Default::default()
                }],
                ..Default::default()
            },
            SpecificationEntry {
                id: "INACTIVE".to_string(),
                status: Some(SpecificationStatus::Draft), // Draft is not active
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Ensure specification design docs exist
    for spec_id in &["ACTIVE", "INACTIVE"] {
        let spec_dir = project_root.join(format!("forge/registry/specifications/{}", spec_id));
        std::fs::create_dir_all(&spec_dir)?;
        std::fs::write(spec_dir.join("specification.md"), format!("# {}", spec_id))?;
    }

    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    let updated = crate::registry::read_manifest(&manifest_path)?;
    let schedule = updated.production_schedule.unwrap();
    assert_eq!(schedule, vec!["ACTIVE".to_string()]);

    Ok(())
}

#[test]
fn test_sync_with_ears_warnings() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let spec_dir = project_root.join("forge/registry/specifications/S1");
    std::fs::create_dir_all(&spec_dir)?;
    // INVALID EARS: No keyword
    std::fs::write(
        spec_dir.join("specification.md"),
        "# S1\n- Invalid requirement.",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?; // Should print warnings but return Ok

    Ok(())
}
