use anyhow::Result;
use std::path::PathBuf;
use forge_core::sync::SyncTool;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Synchronizing Specifications and Blueprints...");
    let sync_tool = SyncTool::new(cwd);
    sync_tool.sync()?;
    println!("Sync complete.");
    Ok(())
}
