use anyhow::Result;
use std::path::{Path, PathBuf};
use crate::cli::{Cli, Commands};
use crate::commands;

pub async fn run(cli: Cli) -> Result<()> {
    let cwd = std::env::current_dir()?;
    run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

pub async fn run_internal(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
) -> Result<()> {
    match &cli.command {
        Commands::Init => commands::init::run(check_deps, cwd).await,
        Commands::Furnace => commands::furnace::run(cwd).await,
        Commands::TestTools => commands::test_tools::run(cwd).await,
        Commands::Sync => commands::sync::run(cwd).await,
        Commands::Status => commands::status::run(cwd),
        Commands::Stop => commands::furnace::stop(cwd),
        Commands::Vision => commands::vision::run(cwd),
        Commands::Plan => commands::plan::run(cwd),
        Commands::Work {
            continuous,
            max_pulses,
        } => {
            commands::governor::run_with_writer(
                cwd,
                &mut std::io::stdout(),
                *continuous,
                *max_pulses,
                false,
            )
            .await
        }
        Commands::Review => commands::review::run(cwd),
        Commands::Merge => commands::merge::run(cwd),
        Commands::Update => commands::update::run(cwd).await,
    }
}
