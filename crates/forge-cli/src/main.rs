use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

mod app;
mod cli;
mod commands;

use crate::cli::Cli;

pub async fn main_with_args<I, T>(args: I) -> Result<()>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let cwd = std::env::current_dir()?;
    main_with_args_and_cwd(args, cwd).await
}

pub async fn main_with_args_and_cwd<I, T>(args: I, cwd: PathBuf) -> Result<()>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let cli = Cli::try_parse_from(args)?;
    app::run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

#[tokio::main]
async fn main() -> Result<()> {
    main_with_args(std::env::args()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Commands;
    use clap::CommandFactory;
    use std::path::Path;
    use tempfile::tempdir;

    fn mock_check_success(_: &Path) -> Vec<forge_core::init::DependencyCheck> {
        vec![
            forge_core::init::DependencyCheck {
                name: "rustc".to_string(),
                status: true,
            },
            forge_core::init::DependencyCheck {
                name: "cargo".to_string(),
                status: true,
            },
            forge_core::init::DependencyCheck {
                name: "git".to_string(),
                status: true,
            },
            forge_core::init::DependencyCheck {
                name: "cargo-tarpaulin".to_string(),
                status: true,
            },
        ]
    }

    #[test]
    fn test_orchestration_subcommands_exist() {
        let cmd = Cli::command();
        let subcommands: Vec<_> = cmd.get_subcommands().map(|c| c.get_name()).collect();
        assert!(subcommands.contains(&"vision"));
        assert!(subcommands.contains(&"plan"));
        assert!(subcommands.contains(&"work"));
        assert!(subcommands.contains(&"review"));
        assert!(subcommands.contains(&"merge"));
        assert!(subcommands.contains(&"update"));
    }

    #[tokio::test]
    async fn test_run_internal_test_tools_already_running() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        let cli = Cli {
            command: Commands::TestTools,
        };

        let result =
            app::run_internal(cli, forge_core::init::check_dependencies, path.clone()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_run_internal_furnace() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        let cli = Cli {
            command: Commands::Furnace,
        };

        // Run it in the background
        let path_clone = path.clone();
        let handle = tokio::spawn(async move {
            app::run_internal(cli, forge_core::init::check_dependencies, path_clone).await
        });

        // Give it some time to start and create the lock file
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        assert!(path.join("forge/.runtime/furnace.lock").exists());

        handle.abort();
    }

    #[test]
    fn test_furnace_subcommand_exists() {
        let cmd = Cli::command();
        let furnace = cmd.get_subcommands().find(|c| c.get_name() == "furnace");
        assert!(furnace.is_some(), "Furnace subcommand should exist");
    }

    #[tokio::test]
    async fn test_run_internal_sync() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        // Setup minimal registry for sync to not fail
        let manifest_dir = path.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": []
        }"#;
        std::fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        // Mock furnace lock
        std::fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        std::fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

        let cli = Cli {
            command: Commands::Sync,
        };

        let result = app::run_internal(cli, mock_check_success, path.clone()).await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_sync_subcommand_exists() {
        let cmd = Cli::command();
        let sync = cmd.get_subcommands().find(|c| c.get_name() == "sync");
        assert!(sync.is_some(), "Sync subcommand should exist");
    }

    #[tokio::test]
    async fn test_run_internal_status() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        // Setup minimal registry
        let manifest_dir = path.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": []
        }"#;
        std::fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let args = vec!["forge", "status"];
        let result = main_with_args_and_cwd(args, path.clone()).await;
        assert!(result.is_ok());
    }
}
