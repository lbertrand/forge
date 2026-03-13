use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

mod commands;

#[derive(Parser, Debug, Clone)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// Initialize a new Forge project
    Init,
    /// Start the MCP Server (The Furnace)
    Furnace,
    /// A test command that requires the Furnace to be running
    TestTools,
    /// Synchronize Specifications and Blueprints with the Registry
    Sync,
    /// Report the current status of the Forge
    Status,
    /// Stop any existing background Furnace process
    Stop,
    /// Initiate the Vision Phase (spawning the Analyst)
    Vision,
    /// Transition to the Planning Phase (spawning the Planner)
    Plan,
    /// Activate the Facility Governor to autonomously manage implementation
    Work {
        /// Run in non-interactive mode, bypassing confirmation prompts
        #[arg(short, long)]
        continuous: bool,
        /// Maximum number of pulses to execute (useful for automation/testing)
        #[arg(long)]
        max_pulses: Option<u32>,
    },
    /// Initiate the Quality Gate phase (spawning the Chief)
    Review,
    /// Integrate approved tasks into the main branch
    Merge,
    /// Synchronize existing projects with the latest facility assets
    Update,
}

pub async fn run(cli: Cli) -> Result<()> {
    let cwd = std::env::current_dir()?;
    run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

async fn run_internal(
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
    run_internal(cli, forge_core::init::check_dependencies, cwd).await
}

#[tokio::main]
async fn main() -> Result<()> {
    main_with_args(std::env::args()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use forge_core::test_utils::SERIAL_TEST;
    use std::process::Command;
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

        let result = run_internal(cli, forge_core::init::check_dependencies, path.clone()).await;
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
            run_internal(cli, forge_core::init::check_dependencies, path_clone).await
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

        let result = run_internal(cli, mock_check_success, path.clone()).await;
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

    #[test]
    fn test_status_subcommand_exists() {
        let cmd = Cli::command();
        let status = cmd.get_subcommands().find(|c| c.get_name() == "status");
        assert!(status.is_some(), "Status subcommand should exist");
    }

    #[test]
    fn test_stop_subcommand_exists() {
        let cmd = Cli::command();
        let stop = cmd.get_subcommands().find(|c| c.get_name() == "stop");
        assert!(stop.is_some(), "Stop subcommand should exist");
    }

    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }

    #[tokio::test]
    async fn test_main_with_args_init() {
        let path = {
            let _guard = SERIAL_TEST.lock().unwrap();
            let temp_dir = tempdir().unwrap();
            temp_dir.path().to_path_buf()
        };

        // Mock furnace lock
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        let args = vec!["forge", "init"];
        let result = main_with_args_and_cwd(args, path.clone()).await;

        let exists = path.join("forge/registry/manifest.json").exists();

        assert!(result.is_ok());
        assert!(exists);
    }

    #[tokio::test]
    async fn test_run_wrapper() {
        let path = {
            let _guard = SERIAL_TEST.lock().unwrap();
            let temp_dir = tempdir().unwrap();
            temp_dir.path().to_path_buf()
        };

        // Mock furnace lock
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        let cli = Cli {
            command: Commands::Init,
        };
        let result = run_internal(cli, mock_check_success, path.clone()).await;

        let exists = path.join("forge/registry/manifest.json").exists();

        assert!(result.is_ok());
        assert!(exists);
    }

    #[tokio::test]
    async fn test_run_internal_init() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        // Mock furnace lock
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        let cli = Cli {
            command: Commands::Init,
        };

        let result = run_internal(cli, mock_check_success, path.clone()).await;

        assert!(result.is_ok());
        assert!(path.join("forge/registry/manifest.json").exists());
    }

    #[tokio::test]
    async fn test_run_init_fails_on_dependency() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let cli = Cli {
            command: Commands::Init,
        };

        // Mock dependencies to FAILED
        fn mock_check_fail(_: &Path) -> Vec<forge_core::init::DependencyCheck> {
            vec![forge_core::init::DependencyCheck {
                name: "test".to_string(),
                status: false,
            }]
        }

        let result = run_internal(cli, mock_check_fail, path).await;

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Environment verification failed. Please install missing dependencies: test"
        );
    }

    #[tokio::test]
    async fn test_run_function() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let old_cwd = std::env::current_dir().unwrap();
        std::env::set_current_dir(&path).unwrap();

        // Mock furnace lock
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        let cli = Cli {
            command: Commands::Init,
        };

        let _ = run(cli).await;

        std::env::set_current_dir(old_cwd).unwrap();
    }

    #[tokio::test]
    async fn test_run_stop() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let cli = Cli {
            command: Commands::Stop,
        };

        let result = run_internal(cli, |_| Vec::new(), path).await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("The Furnace is not running")
        );
    }

    #[test]
    fn test_main_coverage() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let _ = main();
    }

    #[tokio::test]
    async fn test_run_internal_all_subcommands() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup minimal Git repo
        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "test"])
            .output()
            .unwrap();
        std::fs::write(path.join("initial.txt"), "data").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("add")
            .arg(".")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "init"])
            .output()
            .unwrap();

        // 2. Setup minimal Registry
        let reg_dir = path.join("forge/registry");
        std::fs::create_dir_all(&reg_dir).unwrap();
        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "config": {
                "gates": {
                    "test": "echo PASS"
                }
            },
            "specifications": []
        }"#;
        std::fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // 3. Test various subcommands via run_internal
        let subcommands = vec![
            Commands::Status,
            Commands::Sync,
            Commands::Review,
            Commands::Merge,
        ];

        for cmd in subcommands {
            let cli = Cli { command: cmd };
            let _ = run_internal(cli, mock_check_success, path.clone()).await;
        }
    }

    #[tokio::test]
    async fn test_run_internal_vision() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let cli = Cli {
            command: Commands::Vision,
        };
        let _ = run_internal(cli, mock_check_success, path).await;
    }

    #[tokio::test]
    async fn test_run_internal_plan() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let cli = Cli {
            command: Commands::Plan,
        };
        let _ = run_internal(cli, mock_check_success, path).await;
    }

    #[tokio::test]
    async fn test_run_internal_work() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let cli = Cli {
            command: Commands::Work {
                continuous: false,
                max_pulses: Some(0),
            },
        };
        let _ = run_internal(cli, mock_check_success, path).await;
    }

    #[tokio::test]
    async fn test_run_internal_update() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup git repo for update to not fail immediately on sanity check
        Command::new("git").arg("init").arg(&path).output().unwrap();

        let cli = Cli {
            command: Commands::Update,
        };
        let _ = run_internal(cli, mock_check_success, path).await;
    }
}
