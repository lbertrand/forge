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
    let runtime_dir = cwd.join("forge/.runtime");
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
        cwd: cwd.clone(),
        _usage_lock: usage_file,
    };

    match &cli.command {
        Commands::Init => commands::init::run(check_deps, cwd).await,
        Commands::Furnace { command } => match command {
            crate::cli::FurnaceCommands::Start => commands::furnace::run(cwd).await,
            crate::cli::FurnaceCommands::Stop => commands::furnace::stop(cwd),
        },
        Commands::Sync => commands::sync::run(cwd).await,
        Commands::Status => commands::status::run(cwd),
        Commands::Vision => commands::vision::run(cwd).await,
        Commands::Plan => commands::plan::run(cwd).await,
        Commands::Work {
            max_agents_per_pulse,
        } => {
            crate::commands::work::orchestrator::run_with_writer(
                cwd,
                &mut std::io::stdout(),
                *max_agents_per_pulse,
                shutdown_rx,
            )
            .await
        }
        Commands::Review => commands::review::run(cwd).await,
        Commands::Merge => commands::merge::run(cwd),
        Commands::Update => commands::update::run(cwd).await,
        Commands::Priority => commands::priority::run(cwd).await,
    }
}
