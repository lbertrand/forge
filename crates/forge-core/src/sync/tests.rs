use super::*;
use crate::registry::{
    BlueprintStatus, Manifest, SpecificationEntry, Task, TaskStatus, write_manifest, write_task,
};
use crate::sandbox::Sandbox;

#[test]
fn test_sync_spec_status() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    // 1. Setup Manifest
    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Infrastructure Foundation".to_string(),
            file: "S0001.md".to_string(),
            blueprint: Some("B0001".to_string()),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // 2. Setup Blueprint & Task
    let blueprint_dir = manifest_dir.join("blueprints/B0001");
    std::fs::create_dir_all(blueprint_dir.join("tasks"))?;
    let task_path = blueprint_dir.join("tasks/B0001-T01.json");
    let task = Task {
        id: "B0001-T01".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    write_task(&task_path, &task)?;

    let blueprint_manifest_path = blueprint_dir.join("manifest.json");
    let blueprint = crate::registry::Blueprint {
        id: "B0001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };
    crate::registry::write_blueprint(&blueprint_manifest_path, &blueprint)?;

    // 2.1 Setup Blueprint Markdown
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(
        &blueprint_path,
        "# B0001\nStatus: DRAFT\n## 5. TASK LIST\n| ID | Title |\n|---|---|\n",
    )?;

    // 3. Setup Specification Markdown
    let spec_path = project_root.join("S0001.md");
    std::fs::write(
        &spec_path,
        "# S0001\nStatus: DRAFT\n## 2. FUNCTIONAL REQUIREMENTS\n- Ubiquitous: The system shall work.\n",
    )?;

    // 4. Run Sync
    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    // 5. Verify status was patched to VERIFIED (since task is Completed)
    let updated_content = std::fs::read_to_string(&spec_path)?;
    assert!(updated_content.contains("Status: VERIFIED"));

    Ok(())
}

#[test]
fn test_sync_blueprint_task_list_append() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(blueprint_dir.join("tasks"))?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(
        &blueprint_path,
        "# B1\n\n## 5. TASK LIST\n| ID | Title |\n|---|---|\n",
    )?;

    let task = Task {
        id: "T1".to_string(),
        title: "Test Task".to_string(),
        ..Default::default()
    };
    write_task(&blueprint_dir.join("tasks/T1.json"), &task)?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint("B1", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&blueprint_path)?;
    assert!(content.contains("T1"));
    assert!(content.contains("Test Task"));
    Ok(())
}

#[test]
fn test_sync_blueprint_update_existing_status() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(&blueprint_dir)?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(&blueprint_path, "# B1\nStatus: DRAFT\n")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint("B1", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&blueprint_path)?;
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_specification_update_existing_status() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_path = project_root.join("S1.md");
    std::fs::write(&spec_path, "# S1\nStatus: DRAFT\n")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_specification("S1.md", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&spec_path)?;
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_blueprint_no_header() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(&blueprint_dir)?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(&blueprint_path, "Just some text")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint("B1", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&blueprint_path)?;
    // Should append header and status
    assert!(content.contains("# B1"));
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_spec_no_header() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_path = project_root.join("S1.md");
    std::fs::write(&spec_path, "Just some text")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_specification("S1.md", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&spec_path)?;
    // Should append status after first line if no header
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_specification_empty_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_path = project_root.join("S1.md");
    std::fs::File::create(&spec_path)?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_specification("S1.md", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&spec_path)?;
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_blueprint_with_footer() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(&blueprint_dir)?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(&blueprint_path, "# B1\nStatus: DRAFT\n\nExisting content\n")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint("B1", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&blueprint_path)?;
    assert!(content.contains("Status: VERIFIED"));
    assert!(content.contains("Existing content"));
    Ok(())
}

#[test]
fn test_sync_specification_with_empty_line_after_header() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_path = project_root.join("S1.md");
    std::fs::write(&spec_path, "# S1\n\nSome content\n")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_specification("S1.md", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&spec_path)?;
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_spec_not_found() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    let res = sync_tool.sync_specification("missing.md", "VERIFIED", &mut report);
    assert!(res.is_err());
    Ok(())
}

#[test]
fn test_sync_blueprint_not_found() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    // sync_blueprint returns Ok(()) if file not found (graceful skip)
    let res = sync_tool.sync_blueprint("B_MISSING", "VERIFIED", &mut report);
    assert!(res.is_ok());
    Ok(())
}

#[test]
fn test_sync_existing_status() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_path = project_root.join("S1.md");
    std::fs::write(&spec_path, "# S1\nStatus: VERIFIED\n")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    // Should be no-op
    sync_tool.sync_specification("S1.md", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&spec_path)?;
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_blueprint_no_tasks_dir() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(&blueprint_dir)?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(&blueprint_path, "# B1")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint("B1", "VERIFIED", &mut report)?;

    let content = std::fs::read_to_string(&blueprint_path)?;
    assert!(content.contains("Status: VERIFIED"));
    Ok(())
}

#[test]
fn test_sync_blueprint_manifest_missing() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(), // Missing file field was likely an issue too
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Create empty spec file so sync_specification doesn't fail
    std::fs::write(project_root.join("S1.md"), "# S1")?;

    let sync_tool = SyncTool::new(project_root);
    // B1/manifest.json doesn't exist - sync should still succeed
    sync_tool.sync()?;
    Ok(())
}

#[test]
fn test_sync_write_back_manifest_missing_blueprint() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            blueprint: Some("B1".to_string()),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;
    std::fs::write(project_root.join("S1.md"), "# S1")?;

    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;
    Ok(())
}

#[test]
fn test_sync_all_with_ears_warnings() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "Test Spec".to_string(),
            file: "spec.md".to_string(),
            blueprint: None,
            status: Some(BlueprintStatus::Draft),
        }],
        ..Default::default()
    };
    write_manifest(&manifest_dir.join("manifest.json"), &manifest)?;

    // Create spec file with invalid EARS syntax
    std::fs::write(
        project_root.join("spec.md"),
        "# Test\n\nStatus: Draft\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid requirement\n",
    )?;

    // sync() should succeed but print warnings
    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;
    Ok(())
}

#[test]
fn test_sync_blueprint_invalid_ears_warning() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(blueprint_dir.join("tasks"))?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    // Invalid EARS in blueprint - must be in section 2
    std::fs::write(
        &blueprint_path,
        "# B1\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n",
    )?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint("B1", "VERIFIED", &mut report)?;
    assert!(!report.ears_warnings.is_empty());
    Ok(())
}

#[test]
fn test_sync_specification_invalid_ears_warning() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_path = project_root.join("S1.md");
    std::fs::write(
        &spec_path,
        "# S1\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n",
    )?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_specification("S1.md", "VERIFIED", &mut report)?;
    assert!(!report.ears_warnings.is_empty());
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

    // Create old log
    let archive_dir = project_root.join("forge/archives/B1/T1");
    std::fs::create_dir_all(&archive_dir)?;
    let old_log = archive_dir.join("audit.log");
    std::fs::write(&old_log, "old")?;

    // Set mtime to very old date (2000-01-01)
    let _ = std::process::Command::new("touch")
        .arg("-t")
        .arg("200001010000")
        .arg(&old_log)
        .status()?;

    // 3. Run Sync
    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;

    // 4. Verify old log is gone
    assert!(!old_log.exists(), "Old log should be pruned during sync");

    Ok(())
}

#[test]
fn test_sync_prunes_production_schedule() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        production_schedule: Some(vec!["S1".to_string(), "S2".to_string()]),
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                title: "Active".to_string(),
                file: "S1.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Implementation),
            },
            SpecificationEntry {
                id: "S2".to_string(),
                title: "Inactive".to_string(),
                file: "S2.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Verified),
            },
        ],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    std::fs::write(project_root.join("S1.md"), "# S1")?;
    std::fs::write(project_root.join("S2.md"), "# S2")?;

    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    let updated = crate::registry::read_manifest(&manifest_path)?;
    let schedule = updated.production_schedule.unwrap();
    assert!(schedule.contains(&"S1".to_string()));
    assert!(!schedule.contains(&"S2".to_string()));
    assert_eq!(schedule.len(), 1);

    Ok(())
}

#[test]
fn test_sync_warning_reports() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            file: "S1.md".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Create spec with both EARS and BDD warnings
    std::fs::write(
        project_root.join("S1.md"),
        "# S1\nStatus: DRAFT\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n- GIVEN a THEN c\n",
    )?;

    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;
    Ok(())
}

#[test]
fn test_sync_prune_archives_error_handling() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let mut manifest = Manifest::default();
    manifest.config.retention = Some(crate::registry::RetentionPolicy {
        archive_retention_days: 1,
    });
    write_manifest(&manifest_path, &manifest)?;

    // Create a directory where archives file should be
    let archives_dir = project_root.join("forge/archives");
    std::fs::create_dir_all(&archives_dir).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&archives_dir).unwrap().permissions();
        perms.set_mode(0o000); // Unreadable/Unwritable
        std::fs::set_permissions(&archives_dir, perms).unwrap();
    }

    let sync_tool = SyncTool::new(project_root);
    // sync should still succeed but print a warning
    let res = sync_tool.sync();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&archives_dir).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&archives_dir, perms).unwrap();
    }

    assert!(res.is_ok());
    Ok(())
}

#[test]
fn test_sync_all_with_bdd_warnings() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "Test Spec".to_string(),
            file: "spec.md".to_string(),
            blueprint: None,
            status: Some(BlueprintStatus::Draft),
        }],
        ..Default::default()
    };
    write_manifest(&manifest_dir.join("manifest.json"), &manifest)?;

    // Create spec file with invalid BDD scenario (missing WHEN/THEN)
    std::fs::write(
        project_root.join("spec.md"),
        "# Test\n\nStatus: Draft\n\n## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n* GIVEN a scenario without when/then\n",
    )?;

    // sync() should succeed and print BDD warnings (covers L63-68)
    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;
    Ok(())
}

#[test]
fn test_sync_blueprint_no_tasks_dir_logic() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();
    let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
    std::fs::create_dir_all(&blueprint_dir)?;
    let blueprint_path = blueprint_dir.join("blueprint.md");
    std::fs::write(&blueprint_path, "# B1")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    // tasks_dir does not exist
    sync_tool.sync_blueprint("B1", "APPROVED", &mut report)?;

    let content = std::fs::read_to_string(&blueprint_path)?;
    assert!(content.contains("Status: APPROVED"));
    Ok(())
}
