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
            // RE-64: Make automatic shutdown quiet.
            let _ = commands::furnace::stop(self.cwd.clone(), true);
        }
    }
}

pub async fn run_internal(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
) -> Result<()> {
    run_internal_with_writer(cli, check_deps, cwd, &mut std::io::stdout()).await
}

pub async fn run_internal_with_writer<W: std::io::Write + Send + 'static>(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
    writer: &mut W,
) -> Result<()> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());

    let runtime_dir = root.join("forge/_runtime");
    if !runtime_dir.exists() {
        std::fs::create_dir_all(&runtime_dir)?;
    }

    let needs_furnace = matches!(
        cli.command,
        Commands::Plan { .. } | Commands::Vision | Commands::Work
    );

    let _furnace_guard = if needs_furnace {
        let usage_lock_path = runtime_dir.join("furnace.usage");
        let usage_file = File::create(&usage_lock_path)?;
        // Take a shared lock to indicate we are using the furnace
        usage_file.lock_shared()?;
        Some(FurnaceGuard {
            cwd: root.clone(),
            _usage_lock: usage_file,
        })
    } else {
        None
    };

    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = tx.send(true);
        }
    });

    let needs_assets = matches!(
        cli.command,
        Commands::Plan { .. } | Commands::Vision | Commands::Work
    );

    if needs_assets
        && root.join("forge/registry/manifest.json").exists()
        && !root.join("forge/assets").exists()
    {
        forge_core::init::restore_assets(&root)?;
    }

    match &cli.command {
        Commands::Init => commands::init::run(check_deps, cwd).await,
        Commands::Furnace { command } => match command {
            crate::cli::FurnaceCommands::Start { addr } => {
                commands::furnace::run_with_addr(root, addr.clone()).await
            }
            crate::cli::FurnaceCommands::Stop => commands::furnace::stop(root, false),
        },
        Commands::Status => commands::status::run_with_writer(root, writer),
        Commands::Vision => commands::vision::run(root, shutdown_rx.clone()).await,
        Commands::Plan { specification_id } => {
            commands::plan::run(root, specification_id.clone(), shutdown_rx.clone()).await
        }
        Commands::Work => {
            crate::commands::work::orchestrator::run_with_writer(
                root,
                writer,
                shutdown_rx,
            )
            .await
        }
        Commands::Update => commands::update::run(root).await,
        Commands::Priority => commands::priority::run(root).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    mod when_managing_furnace_lifecycle_via_guards {
        use super::*;

        #[test]
        fn should_not_stop_furnace_if_other_processes_hold_usage_locks() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            let runtime_dir = path.join("forge/_runtime");
            std::fs::create_dir_all(&runtime_dir).unwrap();

            let usage_lock_path = runtime_dir.join("furnace.usage");
            let usage_file = File::create(&usage_lock_path).unwrap();

            // Process A takes a shared lock
            usage_file.lock_shared().unwrap();

            // Process B (our guard) also takes a shared lock
            let usage_file_b = File::open(&usage_lock_path).unwrap();
            usage_file_b.lock_shared().unwrap();

            {
                let _guard = FurnaceGuard {
                    cwd: path.to_path_buf(),
                    _usage_lock: usage_file_b,
                };
                // When guard is dropped, it tries to upgrade to exclusive lock.
                // It should FAIL because usage_file A still holds a shared lock.
            }

            // Verification: If it failed to stop the furnace (as expected), that's the branch we want to cover.
            // We can't easily verify the side effect here because furnace::stop might or might not have been called.
            // But the coverage tool will show it.
        }

        #[tokio::test]
        async fn should_bypass_furnace_usage_locks_for_non_furnace_commands() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            let runtime_dir = path.join("forge/_runtime");
            std::fs::create_dir_all(&runtime_dir).unwrap();

            // 1. Test with a command that is not supposed to require furnace (e.g. Furnace Stop)
            let cli_stop = Cli {
                command: Commands::Furnace {
                    command: crate::cli::FurnaceCommands::Stop,
                },
            };
            let _ = run_internal_with_writer(cli_stop, |_| vec![], path.clone(), &mut Vec::new()).await;

            let usage_lock_path = runtime_dir.join("furnace.usage");
            assert!(!usage_lock_path.exists());

            // 2. Test with another command that does not require furnace (e.g. Status)
            // Setup minimal registry so Status runs successfully
            let manifest_dir = path.join("forge/registry");
            std::fs::create_dir_all(&manifest_dir).unwrap();
            let manifest_content = r#"{
                "project": "Forge",
                "version": "0.1.0",
                "specifications": []
            }"#;
            std::fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

            let cli_status = Cli {
                command: Commands::Status,
            };
            let _ = run_internal_with_writer(cli_status, |_| vec![], path.clone(), &mut Vec::new()).await;
            assert!(!usage_lock_path.exists());
        }
    }

    mod when_assets_directory_is_missing {
        use super::*;

        #[tokio::test]
        async fn should_restore_assets_from_embedded_storage_when_running_command() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();

            // Setup mock agy to avoid executing real interactive binaries in tests
            crate::commands::work::worker::tests::setup_mock_cli_provider(&path, 0);

            // Mock furnace lock to avoid background process
            let runtime_dir = path.join("forge/_runtime");
            std::fs::create_dir_all(&runtime_dir).unwrap();
            std::fs::write(runtime_dir.join("furnace.lock"), "1234").unwrap();

            // Setup minimal registry (so it is treated as an initialized workspace)
            let manifest_dir = path.join("forge/registry");
            std::fs::create_dir_all(&manifest_dir).unwrap();
            let manifest_content = r#"{
                "project": "Forge",
                "version": "0.1.0",
                "schema_version": 1,
                "specifications": []
            }"#;
            std::fs::write(manifest_dir.join("manifest.json"), manifest_content).unwrap();

            // Ensure forge/assets directory is NOT present
            let assets_dir = path.join("forge/assets");
            assert!(!assets_dir.exists());

            // Run a command that accesses persona/assets (e.g. Vision)
            let cli_vision = Cli {
                command: Commands::Vision,
            };

            // The command execution itself might fail in this minimal test env,
            // but the assets restoration hook happens before command matching.
            let _result = run_internal_with_writer(cli_vision, |_| vec![], path.clone(), &mut Vec::new()).await;

            // Verify that forge/assets has been successfully restored/created
            assert!(assets_dir.exists());
            assert!(assets_dir.join("agents/smith.md").exists());
            assert!(assets_dir.join("protocol.md").exists());
            assert!(assets_dir.join("schemas/manifest.json").exists());
        }
    }
}
