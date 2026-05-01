use crate::registry::{Task, write_task};
use crate::sandbox::Sandbox;
use crate::sync::SyncTool;
use anyhow::Result;

#[test]
fn test_sync_blueprint_task_discovery() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let bp_dir = project_root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}",
        spec_id, bp_id
    ));
    std::fs::create_dir_all(bp_dir.join("tasks"))?;
    let blueprint_path = bp_dir.join("blueprint.md");
    std::fs::write(&blueprint_path, "# B001")?;

    let task = Task {
        id: "T01".to_string(),
        blueprint: bp_id.to_string(),
        title: "Test Task".to_string(),
        ..Default::default()
    };
    write_task(&bp_dir.join("tasks/T01.md"), &task, None)?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    let (is_missing, task_entries) = sync_tool.sync_blueprint(spec_id, bp_id, &mut report)?;

    assert!(!is_missing);
    assert_eq!(task_entries.len(), 1);
    assert_eq!(task_entries[0].id, "T01");
    assert_eq!(task_entries[0].title, "Test Task");

    // Verify Markdown remained immutable (not patched)
    let content = std::fs::read_to_string(&blueprint_path)?;
    assert!(!content.contains("TASK LIST"));

    Ok(())
}

#[test]
fn test_sync_blueprint_not_found() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    // sync_blueprint returns (true, empty vec) if file not found
    let (is_missing, task_entries) =
        sync_tool.sync_blueprint("S_MISSING", "B_MISSING", &mut report)?;
    assert!(is_missing);
    assert!(task_entries.is_empty());
    Ok(())
}

#[test]
fn test_sync_blueprint_invalid_ears_warning() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let bp_dir = project_root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}",
        spec_id, bp_id
    ));
    std::fs::create_dir_all(bp_dir.join("tasks"))?;
    let blueprint_path = bp_dir.join("blueprint.md");

    // Invalid EARS in blueprint - must be in section 2
    std::fs::write(
        &blueprint_path,
        "# B001\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n",
    )?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_blueprint(spec_id, bp_id, &mut report)?;
    assert!(!report.ears_warnings.is_empty());
    Ok(())
}
