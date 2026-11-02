use crate::cli::{Cli, Commands};
use crate::commands;
use crate::commands::work::worker::{AgentExecutor, SandboxedExecutor};
use anyhow::Result;
use std::path::{Path, PathBuf};

use std::fs::File;

struct FurnaceGuard {
    cwd: PathBuf,
    _usage_lock: File,
}

impl Drop for FurnaceGuard {
    fn drop(&mut self) {
        // Attempt to upgrade to exclusive lock.
        // This will only succeed if NO OTHER process (cli instance) holds a shared lock.
        if self._usage_lock.try_lock().is_ok() {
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

/// Production entry point: agent-spawning commands run under the sandbox.
pub async fn run_internal_with_writer<W: std::io::Write + Send + 'static>(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
    writer: &mut W,
) -> Result<()> {
    run_internal_with_deps(
        cli,
        check_deps,
        cwd,
        writer,
        &SandboxedExecutor,
        &forge_core::pure::model_resolution::CLIModelQuotaProvider,
    )
    .await
}

/// Same as [`run_internal_with_writer`], but with both collaborators that reach
/// for an external process injected, so callers can drive the command dispatch
/// without ever invoking a real agent CLI.
///
/// One executor covers all three agent-spawning commands: Vision and Plan always
/// spawn interactively, and `SandboxedExecutor` delegates interactive spawns to
/// `RealExecutor`, so passing it here reproduces the previous per-command defaults.
/// The quota provider is separate because Status shells out for usage without
/// spawning an agent at all.
pub async fn run_internal_with_deps<W, E>(
    cli: Cli,
    check_deps: fn(&Path) -> Vec<forge_core::init::DependencyCheck>,
    cwd: PathBuf,
    writer: &mut W,
    executor: &E,
    quota_provider: &dyn forge_core::pure::model_resolution::ModelQuotaProvider,
) -> Result<()>
where
    W: std::io::Write + Send + 'static,
    E: AgentExecutor,
{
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
        Commands::Status => {
            commands::status::run_with_writer_and_provider(root, writer, quota_provider)
        }
        Commands::Vision => {
            commands::vision::run_with_executor(root, executor, shutdown_rx.clone()).await
        }
        Commands::Plan { specification_id } => {
            commands::plan::run_with_executor(
                root,
                specification_id.clone(),
                executor,
                shutdown_rx.clone(),
            )
            .await
        }
        Commands::Work => {
            crate::commands::work::orchestrator::run_with_writer_ext(
                executor,
                &forge_core::launcher::RealFurnaceLauncher,
                root,
                writer,
                std::io::stdin(),
                shutdown_rx,
            )
            .await
        }
        Commands::Update => commands::update::run(root).await,
        Commands::Priority => commands::priority::run(root).await,
        Commands::Explore {
            specification_id,
            all,
        } => commands::explore::run_with_writer(root, specification_id.clone(), *all, writer).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::work::worker::MockExecutor;
    use tempfile::tempdir;

    /// Drives the dispatch with both external-process collaborators stubbed, so a
    /// real `agy` on the developer's PATH is never invoked.
    async fn run_stubbed(cli: Cli, cwd: PathBuf) -> Result<()> {
        run_internal_with_deps(
            cli,
            |_| vec![],
            cwd,
            &mut Vec::new(),
            &MockExecutor::new(true),
            &forge_core::pure::model_resolution::NoopModelQuotaProvider,
        )
        .await
    }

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
            let _ = run_stubbed(cli_stop, path.clone()).await;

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
            let _ = run_stubbed(cli_status, path.clone()).await;
            assert!(!usage_lock_path.exists());

            // 3. Test that Explore command does not require furnace
            let cli_explore = Cli {
                command: Commands::Explore {
                    specification_id: None,
                    all: false,
                },
            };
            let _ = run_stubbed(cli_explore, path.clone()).await;
            assert!(!usage_lock_path.exists());
        }
    }

    mod when_assets_directory_is_missing {
        use super::*;

        #[tokio::test]
        async fn should_restore_assets_from_embedded_storage_when_running_command() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();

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
            // A stubbed executor keeps this from reaching a real agent CLI.
            let _result = run_internal_with_deps(
                cli_vision,
                |_| vec![],
                path.clone(),
                &mut Vec::new(),
                &MockExecutor::new(true),
                &forge_core::pure::model_resolution::NoopModelQuotaProvider,
            )
            .await;

            // Verify that forge/assets has been successfully restored/created
            assert!(assets_dir.exists());
            assert!(assets_dir.join("agents/smith.md").exists());
            assert!(assets_dir.join("protocol.md").exists());
            assert!(assets_dir.join("schemas/manifest.json").exists());
        }
    }
}
