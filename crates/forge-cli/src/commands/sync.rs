use anyhow::Result;
use forge_core::sync::SyncTool;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Synchronizing Specifications and Blueprints...");

    let tool = SyncTool::new(cwd);
    tool.sync()?;

    println!("Sync complete.");
    Ok(())
}
