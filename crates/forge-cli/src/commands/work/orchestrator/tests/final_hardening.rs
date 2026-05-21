use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::dispatcher::Dispatcher;
use crate::commands::work::orchestrator::{TaskContext, run_with_writer_inner};
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::executor::AgentProcess;
use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig};
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::collections::HashMap;
use std::fs;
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
            })
        }
    }

    let executor = ShutdownTriggerExecutor { tx };
    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_orchestrator_read_manifest_error_mid_loop() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    struct CorruptorExecutor {
        manifest_path: std::path::PathBuf,
    }
    impl AgentExecutor for CorruptorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            std::fs::write(&self.manifest_path, "invalid json").unwrap();
            let (tx_res, rx_res) = tokio::sync::oneshot::channel();
            let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx_res,
            })
        }
    }

    let executor = CorruptorExecutor {
        manifest_path: path.join("forge/registry/manifest.json"),
    };
    let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(res.is_err());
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
            run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx).await;
    }
}

#[tokio::test]
async fn test_orchestrator_detect_deadlocks_error_mid_loop() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    struct DeadlockCorruptorExecutor {
        manifest_path: std::path::PathBuf,
    }
    impl AgentExecutor for DeadlockCorruptorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            let mut manifest: registry::Manifest =
                serde_json::from_str(&std::fs::read_to_string(&self.manifest_path).unwrap())
                    .unwrap();
            manifest.specifications[0].blueprints[0].tasks[0].depends_on = vec!["T02".to_string()];
            let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
            t2.id = "T02".to_string();
            t2.depends_on = vec!["T01".to_string()];
            manifest.specifications[0].blueprints[0].tasks.push(t2);
            std::fs::write(
                &self.manifest_path,
                serde_json::to_string(&manifest).unwrap(),
            )
            .unwrap();

            let (tx_res, rx_res) = tokio::sync::oneshot::channel();
            let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx_res,
            })
        }
    }

    let executor = DeadlockCorruptorExecutor {
        manifest_path: path.join("forge/registry/manifest.json"),
    };
    let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Circular dependency detected")
    );
}

#[tokio::test]
async fn test_orchestrator_in_flight_stuck_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Setup: T01 is READY, T02 is STUCK
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
    t2.id = "T02".to_string();
    t2.status = TaskStatus::Stuck;
    manifest.specifications[0].blueprints[0].tasks.push(t2);
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let t02_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
    let mut task2 = registry::read_task(
        &path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md"),
    )
    .unwrap();
    task2.id = "T02".to_string();
    task2.status = TaskStatus::Stuck;
    write_task(&t02_path, &task2, None).unwrap();

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\ny\n"); // Approval for T01, then approval for T02 escalation

    let executor = MockExecutor::new(true);
    let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Task is STUCK"));
}

#[tokio::test]
async fn test_orchestrator_archival_sweep_failure_coverage() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let workspace_path = path.join("forge/.runtime/workspaces/S0001-B001-T01");
    fs::create_dir_all(&workspace_path).unwrap();

    let task_runtime_dir = path.join("forge/.runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&task_runtime_dir).unwrap();
    fs::write(task_runtime_dir.join("pulse.json"), "{}").unwrap();

    let archive_parent = path.join("forge/archives");
    fs::create_dir_all(&archive_parent).unwrap();
    fs::remove_dir_all(&archive_parent).unwrap();
    fs::write(&archive_parent, "").unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Archival sweep failed"));
}

#[tokio::test]
async fn test_orchestrator_task_missing_from_map_mid_loop() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    struct TaskInjectorExecutor {
        manifest_path: std::path::PathBuf,
    }
    impl AgentExecutor for TaskInjectorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            // 1. Mark current task (T01) as COMPLETED so we don't loop on it
            let mut manifest: registry::Manifest =
                serde_json::from_str(&std::fs::read_to_string(&self.manifest_path).unwrap())
                    .unwrap();
            manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Completed;

            // 2. Inject a new STUCK task (T02) into manifest that was NOT there during all_tasks scan
            // Crucially, we MUST create T02.md so SyncTool passes, even if it's not in all_tasks.
            let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
            t2.id = "T02".to_string();
            t2.status = TaskStatus::Stuck;
            manifest.specifications[0].blueprints[0].tasks.push(t2);
            std::fs::write(
                &self.manifest_path,
                serde_json::to_string(&manifest).unwrap(),
            )
            .unwrap();

            let t2_path = self
                .manifest_path
                .parent()
                .unwrap()
                .join("specifications/S0001/blueprints/B001/tasks/T02.md");
            fs::create_dir_all(t2_path.parent().unwrap()).unwrap();
            fs::write(&t2_path, "# T02").unwrap();

            let (tx_res, rx_res) = tokio::sync::oneshot::channel();
            let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx_res,
            })
        }
    }

    let executor = TaskInjectorExecutor {
        manifest_path: path.join("forge/registry/manifest.json"),
    };

    // T01 is READY. It will trigger executor.start() in Loop 1.
    // Loop 2 will then see T02 is STUCK but missing from all_tasks.
    let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}

#[tokio::test]
async fn test_orchestrator_read_manifest_error_mid_loop_coverage() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");

    struct CorruptorExecutor {
        manifest_path: std::path::PathBuf,
    }
    impl AgentExecutor for CorruptorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            std::fs::write(&self.manifest_path, "invalid json").unwrap();
            let (tx_res, rx_res) = tokio::sync::oneshot::channel();
            let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx_res,
            })
        }
    }

    let executor = CorruptorExecutor {
        manifest_path: path.join("forge/registry/manifest.json"),
    };
    let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_orchestrator_preflight_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create an inconsistency: manifest points to T02 but T02.md doesn't exist
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0]
        .tasks
        .push(registry::manifest::TaskEntry {
            id: "T02".to_string(),
            title: "Missing Task".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        });
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let executor = MockExecutor::new(true);

    let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(res.is_err());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Registry inconsistencies detected"));
}

#[tokio::test]
async fn test_orchestrator_preflight_warnings() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create an EARS warning in specification.md
    let spec_path = path.join("forge/registry/specifications/S0001/specification.md");
    let mut spec_content = fs::read_to_string(&spec_path).unwrap();
    // Header must contain "functional requirements"
    // Text must contain "shall" to be checked, but fail Keyword check
    spec_content.push_str("\n\n## 2. Functional Requirements\n- The system shall be fast.");
    fs::write(&spec_path, spec_content).unwrap();

    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");
    let executor = MockExecutor::new(true);

    // It should NOT fail, just warn and continue (breaking at IDLE)
    let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(res.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("EARS syntax warnings detected"));
}

#[tokio::test]
async fn test_dispatcher_executor_error_review() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    let mut all_tasks = HashMap::new();
    let global_id = "S0001-B001-T01".to_string();
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let task = registry::read_task(&task_path).unwrap();

    all_tasks.insert(
        global_id.clone(),
        TaskContext {
            task,
            path: task_path.clone(),
            blueprint_path: path
                .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
            specification_path: path.join("forge/registry/specifications/S0001/specification.md"),
            vision_path: Some(path.join("forge/registry/vision.md")),
            specification_id: "S0001".to_string(),
        },
    );

    let mut resolver_map = HashMap::new();
    resolver_map.insert(
        global_id.clone(),
        forge_core::pure::graph_solver::ResolverTask {
            id: global_id.clone(),
            status: TaskStatus::Review,
            depends_on: vec![],
            blocks: vec![],
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
        },
    );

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

    // Use a transient error (Rate limit) to force handle_task_error to return Err
    struct TransientErrorExecutor;
    impl AgentExecutor for TransientErrorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            Err(anyhow::anyhow!("Rate limit reached"))
        }
    }

    let executor = TransientErrorExecutor;
    let mut buffer = Vec::new();
    let mut reader = Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let mut dispatcher = Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("API limit or transient error reached")
    );
}

#[tokio::test]
async fn test_dispatcher_executor_error_ready() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    let mut all_tasks = HashMap::new();
    let global_id = "S0001-B001-T01".to_string();
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let task = registry::read_task(&task_path).unwrap();

    all_tasks.insert(
        global_id.clone(),
        TaskContext {
            task,
            path: task_path.clone(),
            blueprint_path: path
                .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
            specification_path: path.join("forge/registry/specifications/S0001/specification.md"),
            vision_path: Some(path.join("forge/registry/vision.md")),
            specification_id: "S0001".to_string(),
        },
    );

    let mut resolver_map = HashMap::new();
    resolver_map.insert(
        global_id.clone(),
        forge_core::pure::graph_solver::ResolverTask {
            id: global_id.clone(),
            status: TaskStatus::Ready,
            depends_on: vec![],
            blocks: vec![],
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
        },
    );

    // Pulse state is REQUIRED for process_ready_task_inner to not skip
    let pulse = registry::TaskPulse {
        context: Some(registry::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::Implementation,
            status: Some(TaskStatus::Ready),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, "S0001-B001-T01").unwrap();

    // Use a transient error (Rate limit) to force handle_task_error to return Err
    struct TransientErrorExecutor;
    impl AgentExecutor for TransientErrorExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            Err(anyhow::anyhow!("Rate limit reached"))
        }
    }

    let executor = TransientErrorExecutor;
    let mut buffer = Vec::new();
    let mut reader = Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let mut dispatcher = Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("API limit or transient error reached")
    );
}

#[tokio::test]
async fn test_dispatcher_in_flight_robustness_proposed() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    let mut all_tasks = HashMap::new();
    let global_id = "S0001-B001-T01".to_string();
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let task = registry::read_task(&task_path).unwrap();

    all_tasks.insert(
        global_id.clone(),
        TaskContext {
            task,
            path: task_path.clone(),
            blueprint_path: path
                .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
            specification_path: path.join("forge/registry/specifications/S0001/specification.md"),
            vision_path: Some(path.join("forge/registry/vision.md")),
            specification_id: "S0001".to_string(),
        },
    );

    let mut resolver_map = HashMap::new();
    resolver_map.insert(
        global_id.clone(),
        forge_core::pure::graph_solver::ResolverTask {
            id: global_id.clone(),
            status: TaskStatus::Proposed,
            depends_on: vec![],
            blocks: vec![],
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
        },
    );

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let mut reader = Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // Delete file BEFORE dispatch but keep it in all_tasks
    let _ = std::fs::remove_file(&task_path);

    let mut dispatcher = Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await
        .unwrap();

    assert!(result.is_none());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}

#[tokio::test]
async fn test_dispatcher_in_flight_robustness_review() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    let mut all_tasks = HashMap::new();
    let global_id = "S0001-B001-T01".to_string();
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let task = registry::read_task(&task_path).unwrap();

    all_tasks.insert(
        global_id.clone(),
        TaskContext {
            task,
            path: task_path.clone(),
            blueprint_path: path
                .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
            specification_path: path.join("forge/registry/specifications/S0001/specification.md"),
            vision_path: Some(path.join("forge/registry/vision.md")),
            specification_id: "S0001".to_string(),
        },
    );

    let mut resolver_map = HashMap::new();
    resolver_map.insert(
        global_id.clone(),
        forge_core::pure::graph_solver::ResolverTask {
            id: global_id.clone(),
            status: TaskStatus::Review,
            depends_on: vec![],
            blocks: vec![],
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
        },
    );

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let mut reader = Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // Delete file BEFORE dispatch but keep it in all_tasks
    let _ = std::fs::remove_file(&task_path);

    let mut dispatcher = Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await
        .unwrap();

    assert!(result.is_none());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}
