use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use crate::commands::work::worker::executor::{AgentExecutor, AgentProcess, SpawnConfig};
use anyhow::Result;
use forge_core::registry::{self, Task, TaskStatus, write_manifest, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::io::Cursor;
use tempfile::tempdir;
use tokio::sync::watch;

#[tokio::test]
async fn test_orchestrator_loop_head_shutdown_via_deprecated() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (tx, shutdown_rx) = watch::channel(false);

    struct ShutdownOnWrite {
        inner: Vec<u8>,
        tx: watch::Sender<bool>,
        triggered: std::sync::atomic::AtomicBool,
    }
    impl std::io::Write for ShutdownOnWrite {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let s = String::from_utf8_lossy(buf);
            if s.contains("Cleaning up DEPRECATED task")
                && !self
                    .triggered
                    .swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                let _ = self.tx.send(true);
            }
            self.inner.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    unsafe impl Send for ShutdownOnWrite {}

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();

    // T01 is READY
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;

    // Add T02 as Deprecated
    manifest.specifications[0].blueprints[0]
        .tasks
        .push(registry::manifest::TaskEntry {
            id: "T02".to_string(),
            title: "Deprecated Task".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        });
    write_manifest(&manifest_path, &manifest).unwrap();

    // Ensure T01.md has correct status
    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t01 = registry::read_task(&t01_path).unwrap();
    t01.status = TaskStatus::Ready;
    write_task(&t01_path, &t01, None).unwrap();

    // Create T02.md to satisfy SyncTool
    let t02_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
    let t02 = Task {
        id: "T02".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Deprecated,
        ..Default::default()
    };
    write_task(&t02_path, &t02, None).unwrap();

    // Ensure T02 has a runtime directory to trigger cleanup log
    let t02_runtime = path.join("forge/.runtime/tasks/S0001-B001-T02");
    std::fs::create_dir_all(&t02_runtime).unwrap();

    let mut writer = ShutdownOnWrite {
        inner: Vec::new(),
        tx: tx.clone(),
        triggered: std::sync::atomic::AtomicBool::new(false),
    };
    let reader = Cursor::new(b"y\n");
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut writer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_orchestrator_loop_head_shutdown_deterministic_via_proposed() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (tx, shutdown_rx) = watch::channel(false);

    struct ShutdownOnRework {
        inner: Vec<u8>,
        tx: watch::Sender<bool>,
        triggered: std::sync::atomic::AtomicBool,
    }
    impl std::io::Write for ShutdownOnRework {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let s = String::from_utf8_lossy(buf);
            // Trigger shutdown on the log message that happens at the very end of a synchronous task processing iteration
            if s.contains("Task REJECTED by Director")
                && !self
                    .triggered
                    .swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                let _ = self.tx.send(true);
            }
            self.inner.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    unsafe impl Send for ShutdownOnRework {}

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    // Set T01 as Proposed
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
    write_manifest(&manifest_path, &manifest).unwrap();

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t01 = registry::read_task(&t01_path).unwrap();
    t01.status = TaskStatus::Proposed;
    write_task(&t01_path, &t01, None).unwrap();

    // Prepare pulse state to allow transition to ReworkRequired
    let pulse = registry::TaskPulse {
        context: Some(registry::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::Proposed,
            status: Some(TaskStatus::Proposed),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut writer = ShutdownOnRework {
        inner: Vec::new(),
        tx: tx.clone(),
        triggered: std::sync::atomic::AtomicBool::new(false),
    };
    // Input: 'r' for rework, then some feedback for the instructions prompt
    let reader = Cursor::new(b"r\nSome feedback\n");
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut writer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    assert!(writer.triggered.load(std::sync::atomic::Ordering::SeqCst));
    assert!(String::from_utf8_lossy(&writer.inner).contains("Task REJECTED by Director"));
}

#[tokio::test]
async fn test_dispatcher_task_file_missing_during_execution() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
    write_manifest(&manifest_path, &manifest).unwrap();

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let t01_path_clone = t01_path.clone();

    struct FileDeleterExecutor {
        task_path: std::path::PathBuf,
    }
    impl AgentExecutor for FileDeleterExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            // Delete the task file while the "agent" is supposedly starting
            let _ = std::fs::remove_file(&self.task_path);

            let (tx_res, rx_res) = tokio::sync::oneshot::channel();
            // Return an error that looks like "No such file or directory"
            let _ = tx_res.send(Err(anyhow::anyhow!(
                "No such file or directory (os error 2)"
            )));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx_res,
            })
        }
    }

    let executor = FileDeleterExecutor {
        task_path: t01_path_clone,
    };
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}

#[tokio::test]
async fn test_dispatcher_review_task_path() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
    write_manifest(&manifest_path, &manifest).unwrap();

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t01 = registry::read_task(&t01_path).unwrap();
    t01.status = TaskStatus::Review;
    write_task(&t01_path, &t01, None).unwrap();

    // Prepare pulse for Chief
    let pulse = registry::TaskPulse {
        context: Some(registry::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    // Since mock executor doesn't change status, it will probably return Success after handling error
}

#[tokio::test]
async fn test_dispatcher_shutdown_during_ready_task() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (tx, shutdown_rx) = watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
    write_manifest(&manifest_path, &manifest).unwrap();

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t01 = registry::read_task(&t01_path).unwrap();
    t01.status = TaskStatus::Ready;
    write_task(&t01_path, &t01, None).unwrap();

    struct DelayExecutor {
        tx: watch::Sender<bool>,
        inner: MockExecutor,
    }
    impl AgentExecutor for DelayExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            // Trigger shutdown immediately
            let _ = self.tx.send(true);
            // Delay to let the select loop pick up the shutdown
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            self.inner.start(config).await
        }
    }

    let executor = DelayExecutor {
        tx,
        inner: MockExecutor::new(true),
    };
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_dispatcher_shutdown_during_review_task() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (tx, shutdown_rx) = watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
    write_manifest(&manifest_path, &manifest).unwrap();

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t01 = registry::read_task(&t01_path).unwrap();
    t01.status = TaskStatus::Review;
    write_task(&t01_path, &t01, None).unwrap();

    let pulse = registry::TaskPulse {
        context: Some(registry::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "S0001-B001-T01").unwrap();

    struct DelayExecutor {
        tx: watch::Sender<bool>,
        inner: MockExecutor,
    }
    impl AgentExecutor for DelayExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let _ = self.tx.send(true);
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            self.inner.start(config).await
        }
    }

    let executor = DelayExecutor {
        tx,
        inner: MockExecutor::new(true),
    };
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_dispatcher_task_file_missing_during_proposed() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
    write_manifest(&manifest_path, &manifest).unwrap();

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    // Delete the task file after pre-flight (simulated by deleting before run_with_writer_inner)

    struct DeleterExecutor {
        path: std::path::PathBuf,
    }
    impl AgentExecutor for DeleterExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let _ = std::fs::remove_file(&self.path);
            MockExecutor::new(true).start(config).await
        }
    }
    let executor = DeleterExecutor { path: t01_path };
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    println!("{:?}", result);
    assert!(result.is_ok());
    let _output = String::from_utf8_lossy(&buffer);
}
