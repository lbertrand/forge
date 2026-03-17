use anyhow::Result;
use forge_core::sync::SyncTool;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    let tool = SyncTool::new(cwd);
    tool.sync()?;

    println!("Sync complete.");
    Ok(())
}
