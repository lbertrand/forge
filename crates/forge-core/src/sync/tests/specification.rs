use crate::sandbox::Sandbox;
use crate::sync::SyncTool;
use anyhow::Result;

#[test]
fn test_sync_specification_no_status_patch() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_dir = project_root.join("forge/registry/specifications/S0001");
    std::fs::create_dir_all(&spec_dir)?;
    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S0001\nStatus: DRAFT\n")?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    let inc = sync_tool.sync_specification("S0001", &mut report)?;
    assert!(inc.is_none());

    let content = std::fs::read_to_string(&spec_path)?;
    // Should NOT be patched to VERIFIED
    assert!(content.contains("Status: DRAFT"));
    Ok(())
}

#[test]
fn test_sync_spec_not_found() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    // returns Some(MissingSpecification) if missing
    let inc = sync_tool.sync_specification("missing", &mut report)?;
    assert!(matches!(
        inc,
        Some(crate::sync::Inconsistency::MissingSpecification { .. })
    ));
    Ok(())
}

#[test]
fn test_sync_specification_invalid_ears_warning() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let spec_dir = project_root.join("forge/registry/specifications/S0001");
    std::fs::create_dir_all(&spec_dir)?;
    let spec_path = spec_dir.join("specification.md");
    std::fs::write(
        &spec_path,
        "# S0001\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n",
    )?;

    let sync_tool = SyncTool::new(project_root);
    let mut report = crate::validator::ValidationReport::default();
    sync_tool.sync_specification("S0001", &mut report)?;
    assert!(!report.ears_warnings.is_empty());
    Ok(())
}
