use anyhow::Result;
use forge_core::launcher::ensure_furnace_running_in_dir;
use forge_core::sync::SyncTool;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Synchronizing Specifications and Blueprints...");
    
    // Ensure furnace is running before sync if it uses any tools
    ensure_furnace_running_in_dir(&cwd).await?;

    let tool = SyncTool::new(cwd);
    tool.sync()?;

    println!("Sync complete.");
    Ok(())
}
