use anyhow::Result;
use forge_core::sync::SyncTool;
use std::path::PathBuf;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Synchronizing Specifications and Blueprints...");
    let sync_tool = SyncTool::new(cwd);
    sync_tool.sync()?;
    println!("Sync complete.");
    Ok(())
}
