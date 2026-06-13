use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use crate::commands::work::worker::spawner::spawn_agent;
use anyhow::Result;
use forge_core::launcher::ensure_furnace_running_in_dir;
use std::path::PathBuf;
use tokio::sync::watch::Receiver;

pub async fn run(cwd: PathBuf, shutdown_rx: Receiver<bool>) -> Result<()> {
    run_with_executor(cwd, &RealExecutor, shutdown_rx).await
}

pub async fn run_with_executor(
    cwd: PathBuf,
    executor: &impl AgentExecutor,
    shutdown_rx: Receiver<bool>,
) -> Result<()> {
    println!("Vision Phase Initiated (Analyst active)");
    ensure_furnace_running_in_dir(&cwd).await?;

    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());

    let config = SpawnConfig {
        project_root: &root,
        workspace_path: &root,
        task_id: None,
        global_id: None,
        specification_id: None,
        blueprint_id: None,
        persona_name: "analyst",
        is_interactive: true,
        extra_instruction: None,
        timeout_minutes: None,
    };

    spawn_agent(executor, config, shutdown_rx).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::work::worker::executor::{AgentProcess, CLIProvider};
    use std::fs;
    use tempfile::tempdir;

    mod when_running_analyst {
        use super::*;

        #[tokio::test]
        async fn should_spawn_interactive_analyst_successfully() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            // Create furnace lock to satisfy auto-launch
            fs::create_dir_all(path.join("forge/_runtime")).unwrap();
            fs::write(path.join("forge/_runtime/furnace.lock"), "1234").unwrap();

            let (_tx, rx) = tokio::sync::watch::channel(false);

            // Define a custom executor to verify SpawnConfig
            struct TestExecutor;
            impl AgentExecutor for TestExecutor {
                async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                    assert!(config.is_interactive);
                    assert_eq!(config.persona_name, "analyst");
                    assert!(config.global_id.is_none());
                    assert_eq!(config.workspace_path, config.project_root);

                    // Return a successful dummy process
                    let (etx, erx) = tokio::sync::oneshot::channel();
                    #[cfg(unix)]
                    let status = {
                        use std::os::unix::process::ExitStatusExt;
                        std::process::ExitStatus::from_raw(0)
                    };
                    #[cfg(windows)]
                    let status = unsafe { std::mem::transmute(0i32) };

                    let _ = etx.send(Ok(status));
                    Ok(AgentProcess {
                        stdout: None,
                        stderr: None,
                        exit_status: erx,
                        pgid: None,
                    })
                }
            }

            let result = run_with_executor(path.to_path_buf(), &TestExecutor, rx).await;
            assert!(result.is_ok());
        }

        #[tokio::test]
        async fn should_inject_facility_context_into_analyst() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            // Create forge root structure
            fs::create_dir_all(path.join("forge/_runtime")).unwrap();
            fs::create_dir_all(path.join("forge/registry")).unwrap();
            fs::write(path.join("forge/_runtime/furnace.lock"), "1234").unwrap();
            fs::write(path.join("forge/FORGE.md"), "# Facility Context").unwrap();
            fs::write(path.join("forge/registry/manifest.json"), "{}").unwrap();

            let (_tx, rx) = tokio::sync::watch::channel(false);

            struct TestExecutor;
            impl AgentExecutor for TestExecutor {
                async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                    let provider = CLIProvider::discover();
                    let prompt = config.build_prompt(&provider);
                    assert!(prompt.contains(&provider.format_file_ref("forge/FORGE.md")));
                    assert!(
                        prompt.contains(&provider.format_file_ref("forge/registry/manifest.json"))
                    );

                    let (etx, erx) = tokio::sync::oneshot::channel();
                    #[cfg(unix)]
                    let status = {
                        use std::os::unix::process::ExitStatusExt;
                        std::process::ExitStatus::from_raw(0)
                    };
                    #[cfg(windows)]
                    let status = unsafe { std::mem::transmute(0i32) };
                    let _ = etx.send(Ok(status));

                    Ok(AgentProcess {
                        stdout: None,
                        stderr: None,
                        exit_status: erx,
                        pgid: None,
                    })
                }
            }

            let result = run_with_executor(path.to_path_buf(), &TestExecutor, rx).await;
            assert!(result.is_ok());
        }
    }
}
