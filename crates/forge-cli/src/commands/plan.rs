use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use crate::commands::work::worker::spawner::spawn_agent;
use anyhow::Result;
use forge_core::launcher::ensure_furnace_running_in_dir;
use std::path::PathBuf;
use tokio::sync::watch::Receiver;

pub async fn run(
    cwd: PathBuf,
    specification_id: Option<String>,
    shutdown_rx: Receiver<bool>,
) -> Result<()> {
    run_with_executor(cwd, specification_id, &RealExecutor, shutdown_rx).await
}

pub async fn run_with_executor(
    cwd: PathBuf,
    specification_id: Option<String>,
    executor: &impl AgentExecutor,
    shutdown_rx: Receiver<bool>,
) -> Result<()> {
    println!("Planning Phase Initiated (Planner active)");
    ensure_furnace_running_in_dir(&cwd).await?;

    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());

    let vision_path = root.join("forge/registry/vision.md");
    let facility_context_path = root.join("GEMINI.md");
    let manifest_path = root.join("forge/registry/manifest.json");

    // Resolve specification path if ID provided
    let (spec_id, specification_path) = if let Some(id) = specification_id {
        let path = root.join(format!(
            "forge/registry/specifications/{}/specification.md",
            id
        ));
        (id, if path.exists() { Some(path) } else { None })
    } else {
        ("S0000".to_string(), None)
    };

    let config = SpawnConfig {
        project_root: &root,
        workspace_path: &root,
        task_id: "PLAN",
        global_id: "S0000-PLAN",
        specification_id: &spec_id,
        blueprint_id: "B000",
        persona_name: "planner",
        is_interactive: true,
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: specification_path.as_deref(),
        vision_path: if vision_path.exists() {
            Some(&vision_path)
        } else {
            None
        },
        facility_context_path: if facility_context_path.exists() {
            Some(&facility_context_path)
        } else {
            None
        },
        manifest_path: if manifest_path.exists() {
            Some(&manifest_path)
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
    async fn test_plan_run_interactive_spawn() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // Create furnace lock to satisfy auto-launch
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

        let (_tx, rx) = tokio::sync::watch::channel(false);

        struct TestExecutor;
        impl AgentExecutor for TestExecutor {
            async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                assert!(config.is_interactive);
                assert_eq!(config.persona_name, "planner");
                assert_eq!(config.global_id, "S0000-PLAN");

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

        let result = run_with_executor(path.to_path_buf(), None, &TestExecutor, rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_plan_injects_specification_context() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // Create forge root structure
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        fs::create_dir_all(path.join("forge/registry/specifications/S0001")).unwrap();
        fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();
        fs::write(
            path.join("forge/registry/specifications/S0001/specification.md"),
            "# Spec 1",
        )
        .unwrap();

        let (_tx, rx) = tokio::sync::watch::channel(false);

        struct TestExecutor;
        impl AgentExecutor for TestExecutor {
            async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                let prompt = config.build_prompt();
                assert!(prompt.contains("@forge/registry/specifications/S0001/specification.md"));
                assert_eq!(config.specification_id, "S0001");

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

        let result = run_with_executor(
            path.to_path_buf(),
            Some("S0001".to_string()),
            &TestExecutor,
            rx,
        )
        .await;
        assert!(result.is_ok());
    }
}
