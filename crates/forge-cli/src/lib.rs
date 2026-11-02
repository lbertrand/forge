use anyhow::Result;
use std::path::PathBuf;

pub mod app;
pub mod cli;
pub mod commands;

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
    let cli = <crate::cli::Cli as clap::Parser>::try_parse_from(args)?;
    app::run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

pub async fn run_with_writer<I, T, W>(cwd: PathBuf, args: I, writer: &mut W) -> Result<()>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
    W: std::io::Write + Send + 'static,
{
    let cli = <crate::cli::Cli as clap::Parser>::try_parse_from(args)?;
    // Note: This still uses the real check_dependencies for simplicity
    app::run_internal_with_writer(cli, forge_core::init::check_dependencies, cwd, writer).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Commands};
    use clap::CommandFactory;
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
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
                name: "cargo-llvm-cov".to_string(),
                status: true,
            },
        ]
    }

    #[test]
    fn test_orchestration_subcommands_exist() {
        let cmd = crate::cli::Cli::command();
        let subcommands: Vec<_> = cmd.get_subcommands().map(clap::Command::get_name).collect();
        assert!(subcommands.contains(&"vision"));
        assert!(subcommands.contains(&"plan"));
        assert!(subcommands.contains(&"work"));
        assert!(subcommands.contains(&"update"));
        assert!(subcommands.contains(&"explore"));
    }

    #[tokio::test]
    async fn test_run_internal_furnace() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        let cli = crate::cli::Cli {
            command: Commands::Furnace {
                command: crate::cli::FurnaceCommands::Start {
                    addr: Some("127.0.0.1:0".to_string()),
                },
            },
        };

        // Run it in the background
        let path_clone = path.clone();
        let handle = tokio::spawn(async move {
            app::run_internal(cli, forge_core::init::check_dependencies, path_clone).await
        });

        // Give it some time to start and create the lock file
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let lock_exists = path.join("forge/_runtime/furnace.lock").exists();

        handle.abort();

        assert!(lock_exists);
    }

    #[tokio::test]
    async fn test_run_internal_status() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        crate::commands::work::worker::tests::setup_mock_cli_provider(&path, 0);

        // Setup minimal registry
        let manifest_dir = path.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "specifications": []
        }"#;
        std::fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

        let args = vec!["forge", "status"];
        let mut output = Vec::new();
        let result = run_with_writer(path.clone(), args, &mut output).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_main_with_args_success() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        crate::commands::work::worker::tests::setup_mock_cli_provider(&path, 0);

        // Setup minimal registry
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{"project":"Test","version":"1.0.0","specifications":[]}"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let args = vec!["forge", "status"];
        let mut output = Vec::new();
        let res = run_with_writer(path, args, &mut output).await;
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn test_main_with_args_full() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        crate::commands::work::worker::tests::setup_mock_cli_provider(&path, 0);

        let old_cwd = std::env::current_dir().unwrap();
        std::env::set_current_dir(&path).unwrap();

        // Setup minimal registry
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{"project":"Test","version":"1.0.0","specifications":[]}"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let args = vec!["forge", "status"];
        let mut output = Vec::new();
        let res = run_with_writer(path, args, &mut output).await;
        assert!(res.is_ok());

        std::env::set_current_dir(old_cwd).unwrap();
    }

    #[tokio::test]
    async fn test_run_with_writer_success() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        crate::commands::work::worker::tests::setup_mock_cli_provider(&path, 0);

        // Setup minimal registry
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{"project":"Test","version":"1.0.0","specifications":[]}"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let mut output = Vec::new();
        let args = vec!["forge", "status"];
        let res = run_with_writer(path, args, &mut output).await;
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn test_run_internal_all_commands() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup minimal registry
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{"project":"Test","version":"1.0.0","specifications":[]}"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // Mock furnace lock to avoid background process
        let runtime_dir = path.join("forge/_runtime");
        fs::create_dir_all(&runtime_dir).unwrap();
        fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

        let commands = vec![
            Commands::Init,
            Commands::Status,
            Commands::Vision,
            Commands::Plan {
                specification_id: None,
            },
            Commands::Update,
            Commands::Priority,
            Commands::Explore {
                specification_id: None,
                all: false,
            },
            Commands::Furnace {
                command: crate::cli::FurnaceCommands::Stop,
            },
            Commands::Work,
        ];

        // Vision, Plan and Work spawn agents and Status shells out for quota; stub
        // both so this never reaches a real `agy` on the developer's PATH.
        let executor = crate::commands::work::worker::MockExecutor::new(true);

        for cmd in commands {
            let cli = Cli { command: cmd };
            let mut output = Vec::new();
            let _ = crate::app::run_internal_with_deps(
                cli,
                mock_check_success,
                path.clone(),
                &mut output,
                &executor,
                &forge_core::pure::model_resolution::NoopModelQuotaProvider,
            )
            .await;
        }
    }

    #[tokio::test]
    async fn test_main_with_args_invalid_cmd() {
        let args = vec!["forge", "invalid-command"];
        let res = main_with_args(args).await;
        assert!(res.is_err());
    }
}
