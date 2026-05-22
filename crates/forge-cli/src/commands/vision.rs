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

    let vision_path = root.join("forge/registry/vision.md");

    let config = SpawnConfig {
        project_root: &root,
        workspace_path: &cwd,
        task_id: "VISION",
        global_id: "S0000-VISION",
        specification_id: "S0000",
        blueprint_id: "B000",
        persona_name: "analyst",
        is_interactive: true,
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: if vision_path.exists() {
            Some(&vision_path)
        } else {
            None
        },
    };

    spawn_agent(executor, config, shutdown_rx).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::work::worker::executor::AgentProcess;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_vision_run_interactive_spawn() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // Create furnace lock to satisfy auto-launch
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

        let (_tx, rx) = tokio::sync::watch::channel(false);

        // Define a custom executor to verify SpawnConfig
        struct TestExecutor;
        impl AgentExecutor for TestExecutor {
            async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                assert!(config.is_interactive);
                assert_eq!(config.persona_name, "analyst");
                assert_eq!(config.global_id, "S0000-VISION");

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
                })
            }
        }

        let result = run_with_executor(path.to_path_buf(), &TestExecutor, rx).await;
        assert!(result.is_ok());
    }
}
