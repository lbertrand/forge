use crate::sandbox::Sandbox;
use crate::sync::SyncTool;
use anyhow::Result;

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
