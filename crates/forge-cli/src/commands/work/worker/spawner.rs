use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use anyhow::Result;
use std::path::Path;

pub async fn spawn_agent(
    _project_root: &Path,
    config: SpawnConfig<'_>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let executor = RealExecutor;
    executor.spawn(config, shutdown_rx).await
}

#[cfg(test)]
pub use crate::commands::work::worker::executor::process_log_line;
