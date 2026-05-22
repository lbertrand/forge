use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::executor::{AgentExecutor, AgentProcess, SpawnConfig};
use forge_core::registry::{Task, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_manifest_not_found() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let mut buffer = Vec::<u8>::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");

    struct DummyExecutor;
    impl AgentExecutor for DummyExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            unreachable!()
        }
    }

    let result =
        run_with_writer_inner(&DummyExecutor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Manifest not found")
    );
}

#[tokio::test]
async fn test_orchestrator_cleanup_runtime_dir_no_workspace() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Deprecated,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let task_runtime_dir = path.join("forge/.runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&task_runtime_dir).unwrap();

    let mut buffer = Vec::<u8>::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");

    struct DummyExecutor;
    impl AgentExecutor for DummyExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            unreachable!()
        }
    }

    let result =
        run_with_writer_inner(&DummyExecutor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    assert!(!task_runtime_dir.exists());
}

#[tokio::test]
async fn test_orchestrator_actual_mid_loop_shutdown() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);

    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let task2_path = b_dir.join("T02.md");
    let task2 = Task {
        id: "T02".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task2_path, &task2, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0]
        .tasks
        .push(forge_core::registry::TaskEntry {
            id: "T02".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        });
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut buffer = Vec::new();
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");

    struct ShutdownTriggerExecutor {
        tx: tokio::sync::watch::Sender<bool>,
        manifest_path: std::path::PathBuf,
    }
    impl AgentExecutor for ShutdownTriggerExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            if config.task_id == Some("T01") {
                let mut manifest: forge_core::registry::Manifest =
                    serde_json::from_str(&std::fs::read_to_string(&self.manifest_path).unwrap())
                        .unwrap();
                manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Completed;
                std::fs::write(
                    &self.manifest_path,
                    serde_json::to_string(&manifest).unwrap(),
                )
                .unwrap();
                let _ = self.tx.send(true);
            }
            let (tx_res, rx_res) = tokio::sync::oneshot::channel();
            let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx_res,
            })
        }
    }

    let executor = ShutdownTriggerExecutor {
        tx,
        manifest_path: manifest_path.clone(),
    };
    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
