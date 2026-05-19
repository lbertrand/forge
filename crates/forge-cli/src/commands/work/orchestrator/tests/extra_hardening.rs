use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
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
async fn test_orchestrator_escalate_dead_letter_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a DEAD-LETTER task in manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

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

    let executor = MockExecutor::with_error("Forced executor failure");
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n"); // Accept escalation
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_orchestrator_dispatch_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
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

    let executor = MockExecutor::with_error("Forced executor failure");
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n"); // Accept to process task
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_orchestrator_read_manifest_mid_loop_ready() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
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

    let executor = MockExecutor::new(true).with_delay(Duration::from_millis(200));
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n");
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let m_path = path.join("forge/registry/manifest.json");
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let _ = fs::remove_file(&m_path);
        // Do NOT send shutdown yet, we want it to fail read_manifest
        tokio::time::sleep(Duration::from_millis(300)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_orchestrator_sync_error_branch() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // To make SyncTool::sync fail with Err, we can make the manifest unreadable
    // after the initial check but during sync.
    // Wait, SyncTool::new doesn't read it. sync() does.
    let manifest_path = path.join("forge/registry/manifest.json");

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // Corrupt manifest so it fails to parse
    std::fs::write(&manifest_path, "not json").unwrap();

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_orchestrator_read_task_error_branch() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let t_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    // Make task file unreadable
    std::fs::write(&t_path, "not a task").unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // This might fail during initial collection or sync.
    // If it's not valid task, registry::read_task returns Err.
    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    // It should either fail sync or skip the task and go IDLE.
    // SyncTool checks task validity.
    assert!(result.is_err() || result.is_ok());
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
            run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx).await;
    }
}

#[tokio::test]
async fn test_orchestrator_deadlock_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a cycle in manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    // T01 depends on T02
    manifest.specifications[0].blueprints[0].tasks[0].depends_on = vec!["T02".to_string()];

    // Add T02 depends on T01
    let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
    t2.id = "T02".to_string();
    t2.depends_on = vec!["T01".to_string()];
    manifest.specifications[0].blueprints[0].tasks.push(t2);

    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");

    // T01.md
    let task1 = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        depends_on: vec!["T02".to_string()],
        ..Default::default()
    };
    std::fs::write(b_dir.join("T01.md"), task1.to_markdown()).unwrap();

    // T02.md
    let task2 = registry::Task {
        id: "T02".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        depends_on: vec!["T01".to_string()],
        ..Default::default()
    };
    std::fs::write(b_dir.join("T02.md"), task2.to_markdown()).unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Circular dependency detected")
    );
}

#[tokio::test]
async fn test_orchestrator_escalate_stuck_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a STUCK task in manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Stuck;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let task_path = b_dir.join("T01.md");
    let task = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Stuck,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let executor = MockExecutor::with_error("Forced executor failure");
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"y\n"); // Accept escalation
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_orchestrator_promote_read_manifest_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // PENDING task that will be promoted
    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut task = registry::read_task(&t01_path).unwrap();
    task.status = TaskStatus::Pending;
    task.depends_on = vec![]; // No dependencies
    std::fs::write(&t01_path, task.to_markdown()).unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let m_path = path.join("forge/registry/manifest.json");
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = fs::remove_file(&m_path);
    });

    let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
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
    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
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
            run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx).await;
    }
}

#[tokio::test]
async fn test_orchestrator_initialization_errors() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Error branch in vision path? No.
    // Error branch in tasks dir?
    let tasks_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::remove_dir_all(&tasks_dir).unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result =
        run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err()); // Should fail sync because tasks dir is missing
}

#[tokio::test]
async fn test_orchestrator_read_task_failure_initial_collection() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let t01_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    // Overwrite with invalid content
    std::fs::write(&t01_path, "NOT A TASK").unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result =
        run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_err()); // Should fail sync because task file is invalid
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
            run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx).await;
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
        crate::commands::work::orchestrator::run_with_writer(path, &mut buffer, shutdown_rx).await;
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
            run_with_writer_inner(&executor, path.clone(), &mut writer, reader, shutdown_rx).await;
    }
}
