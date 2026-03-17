use crate::registry::{Task, write_task};
use crate::sandbox::Sandbox;
use crate::sync::SyncTool;
use anyhow::Result;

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
