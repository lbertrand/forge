use crate::cli::{Cli, Commands};
use crate::commands;
use anyhow::Result;
use std::path::{Path, PathBuf};

struct FurnaceGuard {
    cwd: PathBuf,
}

impl Drop for FurnaceGuard {
    fn drop(&mut self) {
        // We don't care about the error if it's already stopped
        let _ = commands::furnace::stop(self.cwd.clone());
    }
}

pub async fn run_internal(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
) -> Result<()> {
    // Create a guard that will stop the furnace on drop (exit)
    let _furnace_guard = FurnaceGuard { cwd: cwd.clone() };

    match &cli.command {
        Commands::Init => commands::init::run(check_deps, cwd).await,
        Commands::Furnace => commands::furnace::run(cwd).await,
        Commands::TestTools => commands::test_tools::run(cwd).await,
        Commands::Sync => commands::sync::run(cwd).await,
        Commands::Status => commands::status::run(cwd),
        Commands::Stop => commands::furnace::stop(cwd),
        Commands::Vision => commands::vision::run(cwd).await,
        Commands::Plan => commands::plan::run(cwd).await,
        Commands::Work {
            continuous,
            max_pulses,
            max_agents_per_pulse,
        } => {
            commands::governor::run_with_writer(
                cwd,
                &mut std::io::stdout(),
                *continuous,
                *max_pulses,
                *max_agents_per_pulse,
                !*continuous,
            )
            .await
        }
        Commands::Review => commands::review::run(cwd).await,
        Commands::Merge => commands::merge::run(cwd),
        Commands::Update => commands::update::run(cwd).await,
    }
}
