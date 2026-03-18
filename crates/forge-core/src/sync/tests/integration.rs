use crate::registry::{
    BlueprintStatus, Manifest, SpecificationEntry, Task, TaskStatus, write_manifest, write_task,
};
use crate::sandbox::Sandbox;
use crate::sync::SyncTool;
use anyhow::Result;

#[test]
fn test_sync_single_truth_model() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    // 1. Setup Manifest with one spec linked to blueprint, one not.
    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                title: "With Blueprint".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                status: Some(BlueprintStatus::Approved), // To be removed by sync
            },
            SpecificationEntry {
                id: "S2".to_string(),
                title: "Without Blueprint".to_string(),
                file: "S2.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Proposed), // Should be kept
            },
        ],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // 2. Setup Blueprint & Task for S1
    let blueprint_dir = manifest_dir.join("blueprints/B1");
    std::fs::create_dir_all(blueprint_dir.join("tasks"))?;
    let task = Task {
        id: "B1-T1".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    write_task(&blueprint_dir.join("tasks/B1-T1.json"), &task)?;

    // 3. Setup Markdown files
    std::fs::write(project_root.join("S1.md"), "# S1\nStatus: APPROVED")?;
    std::fs::write(project_root.join("S2.md"), "# S2\nStatus: PROPOSED")?;

    // 4. Run Sync
    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    // 5. Verify Single Truth in Manifest
    let updated = crate::registry::read_manifest(&manifest_path)?;
    let s1 = updated
        .specifications
        .iter()
        .find(|s| s.id == "S1")
        .unwrap();
    let s2 = updated
        .specifications
        .iter()
        .find(|s| s.id == "S2")
        .unwrap();

    // S1 has a blueprint, so status should be removed from manifest
    assert!(s1.status.is_none());
    // S2 has no blueprint, so status should be kept
    assert!(s2.status == Some(BlueprintStatus::Proposed));

    // 6. Verify Markdown files remain UNPATCHED (No patching of status lines)
    let s1_md = std::fs::read_to_string(project_root.join("S1.md"))?;
    assert!(s1_md.contains("Status: APPROVED")); // Still Approved in MD even if Verified in logic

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
            id: "S1".to_string(),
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
fn test_sync_unsanitary_workspace() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();
    
    // Initialize git repo
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .arg("init")
        .status()?;

    // Set git user for commit to work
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

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest::default();
    write_manifest(&manifest_path, &manifest)?;

    // Create a dirty file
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
    assert!(res.unwrap_err().to_string().contains("Workspace is not clean"));

    Ok(())
}

#[test]
fn test_sync_administrative_locks() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    let manifest = Manifest {
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let blueprint_dir = manifest_dir.join("blueprints/B1");
    std::fs::create_dir_all(&blueprint_dir)?;
    let blueprint_manifest_path = blueprint_dir.join("manifest.json");
    
    // Set manual status to DRAFT
    let blueprint = crate::registry::Blueprint {
        id: "B1".to_string(),
        status: Some(BlueprintStatus::Draft),
        ..Default::default()
    };
    crate::registry::write_blueprint(&blueprint_manifest_path, &blueprint)?;

    std::fs::write(project_root.join("S1.md"), "# S1\nStatus: DRAFT")?;

    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    let updated_blueprint = crate::registry::read_blueprint(&blueprint_manifest_path)?;
    assert_eq!(updated_blueprint.status, Some(BlueprintStatus::Draft));

    Ok(())
}

#[test]
fn test_sync_with_commit_and_derived_status() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();
    
    // Initialize git repo
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .arg("init")
        .status()?;

    // Set git user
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

    let manifest_dir = project_root.join("forge/registry");
    std::fs::create_dir_all(&manifest_dir)?;
    let manifest_path = manifest_dir.join("manifest.json");

    // S1 has blueprint, will have derived status
    // S2 has no blueprint, will have manifest status
    let manifest = Manifest {
        specifications: vec![
            SpecificationEntry {
                id: "S1".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B1".to_string()),
                ..Default::default()
            },
            SpecificationEntry {
                id: "S2".to_string(),
                file: "S2.md".to_string(),
                status: Some(BlueprintStatus::Proposed),
                ..Default::default()
            },
        ],
        production_schedule: Some(vec!["S1".to_string(), "S2".to_string()]),
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Setup Blueprint B1 (it needs a manifest and a blueprint.md)
    let blueprint_dir = manifest_dir.join("blueprints/B1");
    std::fs::create_dir_all(blueprint_dir.join("tasks"))?;
    
    let blueprint = crate::registry::Blueprint {
        id: "B1".to_string(),
        status: Some(BlueprintStatus::Approved), // Will be changed to None (derived)
        ..Default::default()
    };
    crate::registry::write_blueprint(&blueprint_dir.join("manifest.json"), &blueprint)?;
    
    // blueprint.md with old task list to trigger update
    std::fs::write(blueprint_dir.join("blueprint.md"), "# B1\n\n## 5. TASK LIST\n| Old |\n")?;

    // Create a task to make it Implementation/Approved
    let task = Task {
        id: "B1-T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&blueprint_dir.join("tasks/B1-T1.json"), &task)?;

    // S1.md with old status to trigger update (wait, sync_specification doesn't patch status anymore?)
    // Actually, sync_specification returns true if it "Updates specification" but it says it "doesn't patch status lines anymore"
    // Let's check sync_specification in specification.rs
    std::fs::write(project_root.join("S1.md"), "# S1\nStatus: DRAFT")?;
    std::fs::write(project_root.join("S2.md"), "# S2\nStatus: PROPOSED")?;

    // Commit everything to make it sanitary
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["add", "."])
        .status()?;
    let _ = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["commit", "-m", "initial"])
        .status()?;

    let sync_tool = SyncTool::new(&project_root);
    sync_tool.sync()?;

    // Verify Blueprint manifest status is now None (derived)
    let updated_blueprint = crate::registry::read_blueprint(&blueprint_dir.join("manifest.json"))?;
    assert_eq!(updated_blueprint.status, None);

    // Verify commit happened (HEAD should be different)
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(&project_root)
        .args(["log", "-1", "--pretty=%B"])
        .output()?;
    let log = String::from_utf8_lossy(&output.stdout);
    assert!(log.contains("synchronize Registry statuses and schedule"));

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

    let archive_dir = project_root.join("forge/archives/B1/T1");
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

    std::fs::write(
        project_root.join("S1.md"),
        "# S1\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n- GIVEN a THEN c\n",
    )?;

    let sync_tool = SyncTool::new(project_root);
    sync_tool.sync()?;
    Ok(())
}
