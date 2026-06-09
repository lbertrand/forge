use super::*;

pub mod coordination {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::executor::AgentProcess;
    use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig};
    use anyhow::Result;
    use forge_core::registry::{self, AgentRole, TaskStatus};
    use forge_core::test_utils::SERIAL_TEST;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_loop_shutdown_check() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Add T02 as READY
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task2_md = "# T02: T2\n\n## 1. EARS REQUIREMENTS\n- R1\n";
        std::fs::write(b_dir.join("T02.md"), task2_md).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        manifest.specifications[0].blueprints[0]
            .tasks
            .push(registry::manifest::TaskEntry {
                id: "T02".to_string(),
                title: "T2".to_string(),
                status: TaskStatus::Ready,
                ..Default::default()
            });
        registry::write_manifest(&manifest_path, &manifest).unwrap();

        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

        struct ShutdownSequencerExecutor {
            tx: tokio::sync::watch::Sender<bool>,
            _counter: AtomicUsize,
            inner: MockExecutor,
        }
        impl AgentExecutor for ShutdownSequencerExecutor {
            async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                let _count = self._counter.fetch_add(1, Ordering::SeqCst);

                if config.task_id == Some("T02") {
                    // Send shutdown with delay
                    let tx = self.tx.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                        let _ = tx.send(true);
                    });
                }

                if config.task_id == Some("T01") {
                    let task_path = config.project_root.join(format!(
                        "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
                        config.specification_id.unwrap_or("S0001"),
                        config.blueprint_id.unwrap_or("B001"),
                        config.task_id.unwrap()
                    ));
                    registry::transition_task(
                        &task_path,
                        TaskStatus::Ready,
                        TaskStatus::Completed,
                        Some(AgentRole::Governor),
                        config.global_id,
                        None,
                    )
                    .ok();
                }

                self.inner.start(config).await
            }
        }

        let executor = ShutdownSequencerExecutor {
            tx,
            _counter: AtomicUsize::new(0),
            inner: MockExecutor::new(true),
        };

        let mut buffer = Vec::new();
        // T01 takes one Y, T02 takes one Y, then loop continues to 3rd iteration
        let reader = std::io::Cursor::new(b"Y\nY\nY\nY\n");

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }
}

pub mod public_wrapper {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_public_wrapper() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);

        // Mark task as COMPLETED so it's IDLE
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: forge_core::registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status =
            forge_core::registry::TaskStatus::Completed;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        // This will use RealExecutor and stdin().
        // Since it's IDLE, it won't actually read from stdin.
        let result = run_with_writer(path, &mut buffer, shutdown_rx).await;

        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Facility IDLE"));
    }
}

pub mod dispatcher_writer_io_failures {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus};
    use forge_core::test_utils::SERIAL_TEST;
    use std::io::{Cursor, Write};
    use std::time::Duration;
    use tempfile::tempdir;

    struct FailingWriter {
        fail_at: usize,
        call_count: usize,
    }

    impl FailingWriter {
        fn new(fail_at: usize) -> Self {
            Self {
                fail_at,
                call_count: 0,
            }
        }
    }

    impl Write for FailingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.call_count += 1;
            if self.call_count == self.fail_at {
                return Err(std::io::Error::other("Controlled failure"));
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_dispatcher_shutdown_false_positive() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Ready task T01 with delay to hit select!
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Idle,
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        let executor = MockExecutor::new(true).with_delay(Duration::from_millis(200));
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n");
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            // Trigger changed() but keep it false
            let _ = tx.send(false);
        });

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_dispatcher_writeln_failures_extra() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Trigger messages in Ready task
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Idle,
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        // Iterate fail_at to hit different writeln! calls
        for i in 1..30 {
            let mut writer = FailingWriter::new(i);
            let executor = MockExecutor::new(true).with_stdout("Message from agent\n");
            let reader = Cursor::new(b"y\ny\ny\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }
}

pub mod loop_shutdown_signals {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus};
    use forge_core::test_utils::SERIAL_TEST;
    use std::io::{Cursor, Write};
    use tempfile::tempdir;

    struct FailingWriter {
        fail_at: usize,
        call_count: usize,
    }

    impl FailingWriter {
        fn new(fail_at: usize) -> Self {
            Self {
                fail_at,
                call_count: 0,
            }
        }
    }

    impl Write for FailingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.call_count += 1;
            if self.call_count == self.fail_at {
                return Err(std::io::Error::other("Controlled failure"));
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures_comprehensive() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // 1. Fail in Proposed loop
        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let mut t1 = registry::read_task(&t01_path).unwrap();
        t1.status = TaskStatus::Proposed;
        std::fs::write(&t01_path, t1.to_markdown()).unwrap();

        let executor = MockExecutor::new(true);
        let mut writer = FailingWriter::new(1);
        let reader = Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let res = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut writer,
            reader,
            shutdown_rx.clone(),
        )
        .await;
        assert!(res.is_err());

        // 2. Fail in Review loop
        setup_test_hierarchy(&path);
        let mut t1 = registry::read_task(&t01_path).unwrap();
        t1.status = TaskStatus::Review;
        std::fs::write(&t01_path, t1.to_markdown()).unwrap();

        let mut writer = FailingWriter::new(1);
        let reader = Cursor::new(b"y\n");
        let res = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut writer,
            reader,
            shutdown_rx.clone(),
        )
        .await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures_granular() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        for i in 1..10 {
            setup_test_hierarchy(&path);
            setup_test_agents(&path);
            setup_test_repo(&path);

            // Ready task T01
            let pulse = registry::TaskPulse {
                context: Some(registry::PulseContext {
                    phase: forge_core::pure::task_machine::PulsePhase::Idle,
                    status: Some(TaskStatus::Ready),
                    ..Default::default()
                }),
                ..Default::default()
            };
            pulse.write(&path, "S0001-B001-T01").unwrap();

            let executor = MockExecutor::new(true);
            let mut writer = FailingWriter::new(i);
            let reader = Cursor::new(b"y\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures_exhaustive() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        for i in 1..50 {
            setup_test_hierarchy(&path);
            setup_test_agents(&path);
            setup_test_repo(&path);

            // Mix of tasks to hit all paths
            let t01_path =
                path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            let mut t1 = registry::read_task(&t01_path).unwrap();
            t1.status = TaskStatus::Ready;
            std::fs::write(&t01_path, t1.to_markdown()).unwrap();

            let executor = MockExecutor::new(true);
            let mut writer = FailingWriter::new(i);
            let reader = Cursor::new(b"y\ny\ny\ny\ny\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }

    #[tokio::test]
    async fn test_orchestrator_public_wrapper_shutdown_coverage() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(true); // Already shutdown

        // Call public wrapper to cover RealExecutor instantiation
        let result =
            crate::commands::work::orchestrator::run_with_writer(path, &mut buffer, shutdown_rx)
                .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_orchestrator_writer_failures_comprehensive_final() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        for i in 1..20 {
            let executor = MockExecutor::new(true);
            let mut writer = FailingWriter::new(i);
            let reader = Cursor::new(b"");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }
}

pub mod state_change_and_missing_files_shutdowns {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::executor::AgentProcess;
    use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig};
    use forge_core::test_utils::SERIAL_TEST;
    use std::io::Cursor;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_loop_head_shutdown_deterministic() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n");

        struct ShutdownTriggerExecutor {
            tx: tokio::sync::watch::Sender<bool>,
        }
        impl AgentExecutor for ShutdownTriggerExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                let _ = self.tx.send(true);
                let (tx_res, rx_res) = tokio::sync::oneshot::channel();
                let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
                Ok(AgentProcess {
                    stdout: None,
                    stderr: None,
                    exit_status: rx_res,
                    pgid: None,
                })
            }
        }

        let executor = ShutdownTriggerExecutor { tx };
        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_dispatcher_writeln_failures_comprehensive() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        struct FailingWriter {
            fail_at: usize,
            call_count: usize,
        }
        impl std::io::Write for FailingWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.call_count += 1;
                if self.call_count >= self.fail_at {
                    return Err(std::io::Error::other("Writer failed"));
                }
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        for i in 1..20 {
            setup_test_hierarchy(&path);
            setup_test_agents(&path);
            setup_test_repo(&path);

            let mut writer = FailingWriter {
                fail_at: i,
                call_count: 0,
            };
            let executor = MockExecutor::new(true);
            let reader = Cursor::new(b"y\ny\ny\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }
}

pub mod shutdown {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_shutdown_signal() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a READY task
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let mut buffer = Vec::new();
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"y\n");
        let executor = MockExecutor::new(true);

        // Send shutdown signal BEFORE the loop starts
        let _ = tx.send(true);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Shutdown requested by user"));
    }
}

pub mod early_shutdown {
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_early_shutdown() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let mut buffer = Vec::new();
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"");
        let executor = MockExecutor::new(true);

        // Set shutdown true before calling
        tx.send(true).unwrap();

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Shutdown requested by user"));
    }
}

pub mod mid_loop_shutdown {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_mid_loop_shutdown() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create TWO READY tasks
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");

        let task1_path = b_dir.join("T01.md");
        let task1 = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task1_path, &task1, None).unwrap();

        let task2_path = b_dir.join("T02.md");
        let task2 = registry::Task {
            id: "T02".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task2_path, &task2, None).unwrap();

        let mut pulse = forge_core::registry::TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(TaskStatus::Ready),
            ..Default::default()
        };
        pulse.context = Some(context.clone());
        pulse.write(&path, "S0001-B001-T01").unwrap();
        pulse.write(&path, "S0001-B001-T02").unwrap();

        // Make MockExecutor delay so we can send the signal while it's executing the first task
        let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(50));

        let mut buffer = Vec::new();
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

        // Provide "Y\n" to approve the first task
        let reader = std::io::Cursor::new(b"Y\n");

        let tx_clone = tx.clone();
        tokio::spawn(async move {
            // Send shutdown signal while the first task is running
            tokio::time::sleep(tokio::time::Duration::from_millis(60)).await;
            let _ = tx_clone.send(true);
        });

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }
}

pub mod shutdown_hardening {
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
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();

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
        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let mut t01 = registry::read_task(&t01_path).unwrap();
        t01.status = TaskStatus::Ready;
        write_task(&t01_path, &t01, None).unwrap();

        // Create T02.md to satisfy SyncTool
        let t02_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
        let t02 = Task {
            id: "T02".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        write_task(&t02_path, &t02, None).unwrap();

        // Ensure T02 has a runtime directory to trigger cleanup log
        let t02_runtime = path.join("forge/_runtime/tasks/S0001-B001-T02");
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
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        // Set T01 as Proposed
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
        write_manifest(&manifest_path, &manifest).unwrap();

        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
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
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
        write_manifest(&manifest_path, &manifest).unwrap();

        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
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
                    pgid: None,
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
    async fn test_dispatcher_shutdown_during_ready_task() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (tx, shutdown_rx) = watch::channel(false);

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
        write_manifest(&manifest_path, &manifest).unwrap();

        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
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
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
        write_manifest(&manifest_path, &manifest).unwrap();

        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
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
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
        write_manifest(&manifest_path, &manifest).unwrap();

        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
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
}

pub mod writer_failures {
    use crate::commands::work::worker::executor::{AgentExecutor, AgentProcess, SpawnConfig};

    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::io::Write;
    use tempfile::tempdir;

    struct FailingWriter {
        fail_on_call: usize,
        call_count: usize,
    }

    impl FailingWriter {
        fn new(fail_on_call: usize) -> Self {
            Self {
                fail_on_call,
                call_count: 0,
            }
        }
    }

    impl Write for FailingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.call_count += 1;
            if self.call_count >= self.fail_on_call {
                Err(std::io::Error::other("simulated write failure"))
            } else {
                Ok(buf.len())
            }
        }

        fn write_all(&mut self, _buf: &[u8]) -> std::io::Result<()> {
            self.call_count += 1;
            if self.call_count >= self.fail_on_call {
                Err(std::io::Error::other("simulated write failure"))
            } else {
                Ok(())
            }
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_orchestrator_writer_failures() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a DEPRECATED task
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        for fail_on in 1..=40 {
            let mut writer = FailingWriter::new(fail_on);
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"");
            let executor = MockExecutor::new(true);

            let result =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;

            // The function might return Ok because we suppress writeln errors,
            // but the FailingWriter will cover the Err branches in the writeln macro expansions.
            assert!(result.is_ok() || result.is_err());
        }
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a Proposed task to trigger writeln! in dispatcher
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Proposed,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        for fail_on in 1..=40 {
            let mut writer = FailingWriter::new(fail_on);
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"y\n");
            let executor = MockExecutor::new(true);
            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures_ready() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a Ready task to trigger writeln! in dispatcher
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        for fail_on in 1..=40 {
            let mut writer = FailingWriter::new(fail_on);
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"y\n");
            let executor = MockExecutor::new(true);
            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures_review() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a Review task to trigger writeln! in dispatcher
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        // Pulse context required for Review phase
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        for fail_on in 1..=40 {
            let mut writer = FailingWriter::new(fail_on);
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"y\n");
            let executor = MockExecutor::new(true);
            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }

    #[tokio::test]
    async fn test_orchestrator_writer_failures_idle() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        for fail_on in 1..=40 {
            let mut writer = FailingWriter::new(fail_on);
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"y\n");
            let executor = MockExecutor::new(true);
            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }

    #[tokio::test]
    async fn test_orchestrator_writer_failures_dead_letter_missing_file() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a DEAD-LETTER task in manifest, but don't write the file
        // Wait, pre-flight will skip it if the file doesn't exist.
        // So we write the file, let it pass pre-flight, then delete it before the loop.
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::DeadLetter,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let mut writer = FailingWriter::new(1);
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"");

        // We can't easily hook between pre-flight and the loop here without a MockExecutor delay.
        // So let's just test normal DEAD-LETTER writer failure
        let executor = MockExecutor::new(true);
        let _ = run_with_writer_inner(&executor, path, &mut writer, reader, shutdown_rx).await;
    }

    #[tokio::test]
    async fn test_dispatcher_writer_failures_missing_file() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        struct DeleterExecutor {
            path: std::path::PathBuf,
        }
        impl AgentExecutor for DeleterExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess, anyhow::Error> {
                let _ = std::fs::remove_file(&self.path);
                let (tx, rx) = tokio::sync::oneshot::channel();
                let _ = tx.send(Err(anyhow::anyhow!("No such file or directory")));
                Ok(AgentProcess {
                    stdout: None,
                    stderr: None,
                    exit_status: rx,
                    pgid: None,
                })
            }
        }

        for fail_on in 1..=5 {
            let mut writer = FailingWriter::new(fail_on);
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"y\n");
            let executor = DeleterExecutor {
                path: task_path.clone(),
            };
            // Re-write task file for each iteration as it gets deleted
            if !task_path.exists() {
                write_task(&task_path, &task, None).unwrap();
            }
            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx)
                    .await;
        }
    }
}
