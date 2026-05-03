use crate::cli::{Cli, Commands};
use crate::commands;
use anyhow::Result;
use std::path::{Path, PathBuf};

use fs2::FileExt;
use std::fs::File;

struct FurnaceGuard {
    cwd: PathBuf,
    _usage_lock: File,
}

impl Drop for FurnaceGuard {
    fn drop(&mut self) {
        // Attempt to upgrade to exclusive lock.
        // This will only succeed if NO OTHER process (cli instance) holds a shared lock.
        if self._usage_lock.try_lock_exclusive().is_ok() {
            // We are the last ones using the furnace. Stop it.
            let _ = commands::furnace::stop(self.cwd.clone());
        }
    }
}

pub async fn run_internal(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
) -> Result<()> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());

    let runtime_dir = root.join("forge/.runtime");
    if !runtime_dir.exists() {
        std::fs::create_dir_all(&runtime_dir)?;
    }

    let usage_lock_path = runtime_dir.join("furnace.usage");
    let usage_file = File::create(&usage_lock_path)?;

    // Take a shared lock to indicate we are using the furnace
    usage_file.lock_shared()?;

    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = tx.send(true);
        }
    });

    let _furnace_guard = FurnaceGuard {
        cwd: root.clone(),
        _usage_lock: usage_file,
    };

    match &cli.command {
        Commands::Init => commands::init::run(check_deps, cwd).await,
        Commands::Furnace { command } => match command {
            crate::cli::FurnaceCommands::Start => commands::furnace::run(root).await,
            crate::cli::FurnaceCommands::Stop => commands::furnace::stop(root),
        },
        Commands::Status => commands::status::run(root),
        Commands::Vision => commands::vision::run(root).await,
        Commands::Plan => commands::plan::run(root).await,
        Commands::Work => {
            crate::commands::work::orchestrator::run_with_writer(
                root,
                &mut std::io::stdout(),
                shutdown_rx,
            )
            .await
        }
        Commands::Review => commands::review::run(root).await,
        Commands::Merge => commands::merge::run(root),
        Commands::Update => commands::update::run(root).await,
        Commands::Priority => commands::priority::run(root).await,
    }
}
