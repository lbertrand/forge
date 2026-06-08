use super::*;
use crate::commands::work::worker::MockExecutor;
use crate::commands::work::worker::executor::{AgentProcess, SpawnConfig};
use forge_core::pure::graph_solver::ResolverTask;
use forge_core::registry::{
    BlueprintEntry, Manifest, PulseContext, SpecificationEntry, Task, TaskEntry, TaskPulse,
    TaskStatus,
};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tempfile::tempdir;
use tokio::sync::watch;

fn setup_pulse(root: &Path, global_id: &str, phase: forge_core::registry::PulsePhase) {
    let pulse_dir = root.join("forge/_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_file = pulse_dir.join("pulse.json");
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase,
            ..Default::default()
        }),
        ..Default::default()
    };
    std::fs::write(pulse_file, serde_json::to_string(&pulse).unwrap()).unwrap();
}

fn setup_registry(
    root: &Path,
) -> (
    Manifest,
    HashMap<String, TaskContext>,
    HashMap<String, ResolverTask>,
) {
    // Initialize git repo
    use std::process::Command;
    Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();
    Command::new("git")
        .arg("config")
        .arg("user.email")
        .arg("test@example.com")
        .current_dir(root)
        .output()
        .unwrap();
    Command::new("git")
        .arg("config")
        .arg("user.name")
        .arg("Test User")
        .current_dir(root)
        .output()
        .unwrap();
    // Create an initial commit
    std::fs::write(root.join("README.md"), "# Test").unwrap();
    Command::new("git")
        .arg("add")
        .arg(".")
        .current_dir(root)
        .output()
        .unwrap();
    Command::new("git")
        .arg("commit")
        .arg("-m")
        .arg("Initial commit")
        .current_dir(root)
        .output()
        .unwrap();

    // Create directory structure
    let registry_dir = root.join("forge/registry");
    std::fs::create_dir_all(&registry_dir).unwrap();
    let specs_dir = registry_dir.join("specifications");
    std::fs::create_dir_all(&specs_dir).unwrap();

    let manifest = Manifest {
        production_schedule: Some(vec![
            "S0001-B001-T01".to_string(),
            "S0001-B001-T02".to_string(),
        ]),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "Blueprint 1".to_string(),
                tasks: vec![
                    TaskEntry {
                        id: "T01".to_string(),
                        title: "Task 1".to_string(),
                        status: TaskStatus::Ready,
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T02".to_string(),
                        title: "Task 2".to_string(),
                        status: TaskStatus::Ready,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(
        registry_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let mut all_tasks = HashMap::new();
    let mut resolver_map = HashMap::new();

    let spec_path = specs_dir.join("S0001/specification.md");
    std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
    std::fs::write(&spec_path, "# Spec").unwrap();

    // Task 1 (READY)
    let t1_id = "S0001-B001-T01".to_string();
    let t1_path = specs_dir.join("S0001/blueprints/B001/tasks/T01.md");
    std::fs::create_dir_all(t1_path.parent().unwrap()).unwrap();
    let t1 = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Task 1".to_string(),
        ..Default::default()
    };
    std::fs::write(&t1_path, t1.to_markdown()).unwrap();

    all_tasks.insert(
        t1_id.clone(),
        TaskContext {
            task: t1,
            path: t1_path.clone(),
            specification_id: "S0001".to_string(),
        },
    );

    resolver_map.insert(
        t1_id.clone(),
        ResolverTask {
            id: "T01".to_string(),
            status: TaskStatus::Ready,
            depends_on: vec![],
            blocks: vec![],
            specification: "S0001".to_string(),
            blueprint: "B001".to_string(),
        },
    );
    setup_pulse(
        root,
        &t1_id,
        forge_core::registry::PulsePhase::Implementation,
    );

    // Task 2 (READY)
    let t2_id = "S0001-B001-T02".to_string();
    let t2_path = specs_dir.join("S0001/blueprints/B001/tasks/T02.md");
    std::fs::create_dir_all(t2_path.parent().unwrap()).unwrap();
    let t2 = Task {
        id: "T02".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Task 2".to_string(),
        ..Default::default()
    };
    std::fs::write(&t2_path, t2.to_markdown()).unwrap();

    all_tasks.insert(
        t2_id.clone(),
        TaskContext {
            task: t2,
            path: t2_path.clone(),
            specification_id: "S0001".to_string(),
        },
    );

    resolver_map.insert(
        t2_id.clone(),
        ResolverTask {
            id: "T02".to_string(),
            status: TaskStatus::Ready,
            depends_on: vec![],
            blocks: vec![],
            specification: "S0001".to_string(),
            blueprint: "B001".to_string(),
        },
    );
    setup_pulse(
        root,
        &t2_id,
        forge_core::registry::PulsePhase::Implementation,
    );

    (manifest, all_tasks, resolver_map)
}

#[tokio::test]
async fn test_dispatch_prioritizes_proposed() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T2 Proposed
    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Proposed;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Proposed,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n"); // Approve proposed task
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::Success);
}

#[tokio::test]
async fn test_dispatch_prioritizes_review_over_ready() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T2 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Review,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n"); // Auto-approve spawn
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_some());
    // T2 (Review) should be prioritized over T1 (Ready)
    assert_eq!(result.unwrap().1, WorkerResult::Success);
    assert_eq!(
        executor
            .call_count
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}

#[tokio::test]
async fn test_dispatch_respects_production_schedule_for_ready_tasks() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n"); // Auto-approve spawn
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_some());
    // T1 is first in schedule, so it should be processed.
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    assert_eq!(
        executor
            .call_count
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}

#[tokio::test]
async fn test_dispatch_returns_none_when_no_tasks() {
    let tmp = tempdir().unwrap();
    let manifest = Manifest::default();
    let all_tasks = HashMap::new();
    let resolver_map = HashMap::new();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_none());
}

#[tokio::test]
async fn test_dispatch_handles_shutdown_signal() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(500));
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let handle = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        shutdown_tx.send(true).unwrap();
    });

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Shutdown);
    handle.await.unwrap();
}

#[tokio::test]
async fn test_dispatch_handles_proposed_rework() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Proposed;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Proposed,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("r\nDo better\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Success);
}

#[tokio::test]
async fn test_dispatch_handles_executor_error_in_ready_task() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    let executor = MockExecutor::with_error("Spawn failed");
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // non-transient error returns Ok(Some(WorkerResult::SoftFailure)) because it's handled.
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);

    // Verify failure_count incremented
    let pulse = TaskPulse::read(tmp.path(), "S0001-B001-T01").unwrap();
    assert_eq!(pulse.context.unwrap().failure_count, 1);
}

#[tokio::test]
async fn test_dispatch_handles_transient_error() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    // Rate limit is transient
    let executor = MockExecutor::with_error("Rate limit exceeded");
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    // Transient error should return Ok(Some(WorkerResult::SoftFailure))
    assert!(result.is_ok());
    assert_eq!(result.unwrap().unwrap().1, WorkerResult::SoftFailure);
}

#[tokio::test]
async fn test_dispatch_skips_task_when_context_missing() {
    let tmp = tempdir().unwrap();
    let (manifest, mut all_tasks, resolver_map) = setup_registry(tmp.path());

    all_tasks.remove("S0001-B001-T01");

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 and pick T2
    assert!(result.is_some());
    assert_eq!(
        executor
            .call_count
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}

#[tokio::test]
async fn test_dispatch_handles_proposed_task_disappeared() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Proposed
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;

    // DELETE THE FILE
    std::fs::remove_file(&all_tasks.get("S0001-B001-T01").unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (warning) and move to T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    let output = String::from_utf8(writer).unwrap();
    assert!(output.contains("Warning: Task file disappeared"));
}

#[tokio::test]
async fn test_dispatch_handles_review_task_disappeared() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;

    // DELETE THE FILE
    std::fs::remove_file(&all_tasks.get("S0001-B001-T01").unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (warning) and move to T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    let output = String::from_utf8(writer).unwrap();
    assert!(output.contains("Warning: Task file disappeared"));
}

#[tokio::test]
async fn test_dispatch_handles_ready_task_disappeared() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    // DELETE THE FILE for T1
    std::fs::remove_file(&all_tasks.get("S0001-B001-T01").unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (warning) and move to T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    let output = String::from_utf8(writer).unwrap();
    assert!(output.contains("Warning: Task file disappeared"));
}

#[tokio::test]
async fn test_dispatch_handles_review_shutdown_mid_loop() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    setup_pulse(
        tmp.path(),
        "S0001-B001-T01",
        forge_core::registry::PulsePhase::ReviewPending,
    );

    // Executor that hangs long enough for shutdown signal
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(2000));
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let handle = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        shutdown_tx.send(true).unwrap();
    });

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Shutdown);
    handle.await.unwrap();
}

#[tokio::test]
async fn test_dispatch_receives_messages() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    // Use a custom MockExecutor that sends multiple messages
    struct MsgMock;
    impl AgentExecutor for MsgMock {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(std::process::ExitStatus::from_raw(0)));

            // We can't easily access the mpsc tx from here in this setup
            // but the dispatcher sends its own messages
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
                pgid: None,
            })
        }
    }
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;

    let executor = MsgMock;
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let _result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    let output = String::from_utf8(writer).unwrap();
    // Dispatcher sends "pulse START" and status messages
    assert!(output.contains("pulse START"));
}

struct FailingReader;
impl std::io::Read for FailingReader {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("Forced read error"))
    }
}

#[tokio::test]
async fn test_dispatch_handles_proposed_error() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Proposed;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Proposed,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = FailingReader;
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Forced read error")
    );
}

#[tokio::test]
async fn test_dispatch_handles_review_error() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T2 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Review,
    );

    // MockExecutor returns error for Review task
    let executor = MockExecutor::with_error("Review spawn failed");
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Handled failure returns SoftFailure
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
}

struct FailingWriter;
impl std::io::Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("Forced write error"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("Forced flush error"))
    }
}

#[tokio::test]
async fn test_dispatch_handles_writer_error() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    let executor = MockExecutor::new(true);
    let mut writer = FailingWriter;
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Forced write error")
    );
}

#[tokio::test]
async fn test_dispatch_handles_transient_error_in_review() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T2 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Review,
    );

    // Rate limit is transient
    let executor = MockExecutor::with_error("Rate limit exceeded");
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    // Transient error should return Ok(Some(WorkerResult::SoftFailure))
    assert!(result.is_ok());
    assert_eq!(result.unwrap().unwrap().1, WorkerResult::SoftFailure);
}

#[tokio::test]
async fn test_dispatch_no_schedule() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    manifest.production_schedule = None;

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should still pick a task based on status
    assert!(result.is_some());
}

#[tokio::test]
async fn test_dispatch_handles_shutdown_signal_in_review() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T2 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Review,
    );

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(500));
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let handle = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        shutdown_tx.send(true).unwrap();
    });

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Shutdown);
    handle.await.unwrap();
}

#[tokio::test]
async fn test_dispatch_handles_decline_in_ready() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("n\n"); // Decline spawn
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::UserDeclined);
}

#[tokio::test]
async fn test_dispatch_handles_decline_in_review() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T2 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Review,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("n\n"); // Decline spawn
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::UserDeclined);
}

#[tokio::test]
async fn test_dispatch_multiple_tasks_iteration() {
    let tmp = tempdir().unwrap();
    let (manifest, mut all_tasks, resolver_map) = setup_registry(tmp.path());

    // T1 is READY but missing context
    all_tasks.remove("S0001-B001-T01");
    // T2 is READY and has context

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 and pick T2
    assert!(result.is_some());
    assert_eq!(
        executor
            .call_count
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}

#[tokio::test]
async fn test_dispatch_handles_proposed_decline() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    if let Some(t) = resolver_map.get_mut("S0001-B001-T02") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Proposed;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    setup_pulse(
        tmp.path(),
        "S0001-B001-T02",
        forge_core::registry::PulsePhase::Proposed,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("n\n"); // Decline
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::UserDeclined);
}

#[tokio::test]
async fn test_dispatch_skips_proposed_when_context_missing() {
    let tmp = tempdir().unwrap();
    let (mut manifest, mut all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Proposed but remove context
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
    all_tasks.remove("S0001-B001-T01");

    // Update on disk
    let t1_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t1 = registry::read_task(&t1_path).unwrap();
    t1.status = TaskStatus::Proposed;
    std::fs::write(&t1_path, t1.to_markdown()).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (Proposed) and hit T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
}

#[tokio::test]
async fn test_dispatch_skips_review_when_context_missing() {
    let tmp = tempdir().unwrap();
    let (mut manifest, mut all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Review but remove context
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
    all_tasks.remove("S0001-B001-T01");

    // Update on disk
    let t1_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t1 = registry::read_task(&t1_path).unwrap();
    t1.status = TaskStatus::Review;
    std::fs::write(&t1_path, t1.to_markdown()).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (Review) and hit T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
}

#[tokio::test]
async fn test_dispatch_handles_shutdown_signal_mid_ready_loop() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    // Delay executor to allow shutdown signal to fire
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(500));
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let handle = tokio::spawn(async move {
        // Wait until dispatcher has likely pinned the process_ready_task_inner future
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        shutdown_tx.send(true).unwrap();
    });

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Shutdown);
    handle.await.unwrap();
}

#[tokio::test]
async fn test_dispatch_handles_writer_error_in_proposed() {
    let tmp = tempdir().unwrap();
    let (mut manifest, mut all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Proposed
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
    if let Some(ctx) = all_tasks.get_mut("S0001-B001-T01") {
        ctx.task.status = TaskStatus::Proposed;
    }

    // Update on disk
    let t1_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    let mut t1 = registry::read_task(&t1_path).unwrap();
    t1.status = TaskStatus::Proposed;
    std::fs::write(&t1_path, t1.to_markdown()).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = FailingWriter;
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn test_dispatch_robustness_missing_file() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    // Task T1 exists in all_tasks but we delete its file
    let t1_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    std::fs::remove_file(&t1_path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (missing file) and process T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    assert_eq!(
        executor
            .call_count
            .load(std::sync::atomic::Ordering::SeqCst),
        1 // Only T2 was processed
    );
    let output = String::from_utf8(writer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}

#[tokio::test]
async fn test_dispatch_proposed_robustness_missing_file() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Proposed
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;

    // Delete file
    let t1_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    std::fs::remove_file(&t1_path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (Proposed, missing file) and hit T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    let output = String::from_utf8(writer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}

#[tokio::test]
async fn test_dispatch_review_robustness_missing_file() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;

    // Delete file
    let t1_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
    std::fs::remove_file(&t1_path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should skip T1 (Review, missing file) and hit T2 (Ready)
    assert!(result.is_some());
    assert_eq!(result.unwrap().1, WorkerResult::SoftFailure);
    let output = String::from_utf8(writer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}

#[tokio::test]
async fn test_dispatcher_in_flight_deletion_review() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    setup_pulse(
        tmp.path(),
        "S0001-B001-T01",
        forge_core::registry::PulsePhase::Review,
    );

    struct DeletingExecutor {
        path: PathBuf,
    }
    impl AgentExecutor for DeletingExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            // Delete the task file mid-flight
            std::fs::remove_file(&self.path).unwrap();
            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
                pgid: None,
            })
        }
    }
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;

    let executor = DeletingExecutor {
        path: tmp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md"),
    };
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should return success after swallowing the "No such file or directory" error
    assert_eq!(result.unwrap().1, WorkerResult::Success);
}

#[tokio::test]
async fn test_dispatcher_in_flight_deletion_ready() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    struct DeletingExecutor {
        path: PathBuf,
    }
    impl AgentExecutor for DeletingExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            // Delete the task file mid-flight
            std::fs::remove_file(&self.path).unwrap();
            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
                pgid: None,
            })
        }
    }
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;

    let executor = DeletingExecutor {
        path: tmp
            .path()
            .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md"),
    };
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    // Should return success after swallowing the error
    assert_eq!(result.unwrap().1, WorkerResult::Success);
}

#[tokio::test]
async fn test_dispatch_proposed_writer_failure_warning() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Proposed
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Proposed;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;

    // DELETE THE FILE
    std::fs::remove_file(&all_tasks.get("S0001-B001-T01").unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = FailingWriter;
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Forced write error")
    );
}

#[tokio::test]
async fn test_dispatch_review_writer_failure_warning() {
    let tmp = tempdir().unwrap();
    let (mut manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Make T1 Review
    if let Some(t) = resolver_map.get_mut("S0001-B001-T01") {
        t.status = TaskStatus::Review;
    }
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;

    // DELETE THE FILE
    std::fs::remove_file(&all_tasks.get("S0001-B001-T01").unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = FailingWriter;
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Forced write error")
    );
}

#[tokio::test]
async fn test_dispatch_ready_writer_failure_warning() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());

    // DELETE THE FILE for T1
    std::fs::remove_file(&all_tasks.get("S0001-B001-T01").unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = FailingWriter;
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await;

    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Forced write error")
    );
}

#[tokio::test]
async fn test_agent_process_debug() {
    let (_tx, rx) = tokio::sync::oneshot::channel();
    let process = AgentProcess {
        stdout: None,
        stderr: None,
        exit_status: rx,
        pgid: None,
    };
    let debug = format!("{:?}", process);
    assert!(debug.contains("AgentProcess"));
}

#[tokio::test]
async fn test_dispatcher_immediate_shutdown() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, resolver_map) = setup_registry(tmp.path());
    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(true); // Pre-asserted

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();
    assert_eq!(result.unwrap().1, WorkerResult::Shutdown);
}

#[tokio::test]
async fn test_dispatcher_review_immediate_shutdown() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Set T1 to Review
    let gid = "S0001-B001-T01";
    resolver_map.get_mut(gid).unwrap().status = TaskStatus::Review;
    setup_pulse(
        tmp.path(),
        gid,
        forge_core::registry::PulsePhase::ReviewPending,
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(true); // Pre-asserted

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();
    assert_eq!(result.unwrap().1, WorkerResult::Shutdown);
}

#[tokio::test]
async fn test_dispatcher_proposed_disappeared() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Set T1 to Proposed and remove T2 to isolate T1
    let gid = "S0001-B001-T01";
    resolver_map.get_mut(gid).unwrap().status = TaskStatus::Proposed;
    resolver_map.remove("S0001-B001-T02");
    std::fs::remove_file(&all_tasks.get(gid).unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();
    assert!(result.is_none());
    assert!(
        String::from_utf8(writer)
            .unwrap()
            .contains("Warning: Task file disappeared")
    );
}

#[tokio::test]
async fn test_dispatcher_review_disappeared() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Set T1 to Review and remove T2 to isolate T1
    let gid = "S0001-B001-T01";
    resolver_map.get_mut(gid).unwrap().status = TaskStatus::Review;
    resolver_map.remove("S0001-B001-T02");
    std::fs::remove_file(&all_tasks.get(gid).unwrap().path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();
    assert!(result.is_none());
    assert!(
        String::from_utf8(writer)
            .unwrap()
            .contains("Warning: Task file disappeared")
    );
}

#[tokio::test]
async fn test_dispatcher_empty_dispatch() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Clear all tasks
    resolver_map.clear();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);
    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_none());
}

#[tokio::test]
async fn test_dispatcher_review_file_disappeared_during_execution() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Set T1 to Review on disk and in map
    let gid = "S0001-B001-T01";
    resolver_map.get_mut(gid).unwrap().status = TaskStatus::Review;
    resolver_map.remove("S0001-B001-T02");

    let ctx = all_tasks.get(gid).unwrap();
    let mut task = ctx.task.clone();
    task.status = TaskStatus::Review;
    std::fs::write(&ctx.path, task.to_markdown()).unwrap();

    setup_pulse(
        tmp.path(),
        gid,
        forge_core::registry::PulsePhase::ReviewPending,
    );

    // We want to trigger line 128 in dispatcher.rs:
    // Warning: Task file disappeared AFTER pre-flight

    std::fs::remove_file(&ctx.path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_none());
    assert!(
        String::from_utf8(writer)
            .unwrap()
            .contains("Warning: Task file disappeared after pre-flight")
    );
}

#[tokio::test]
async fn test_dispatch_returns_none_at_end() {
    let tmp = tempdir().unwrap();
    let (manifest, all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Clear all tasks to hit the end of the function
    resolver_map.clear();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert!(result.is_none());
}

#[tokio::test]
async fn test_dispatch_integrates_approved_task() {
    let tmp = tempdir().unwrap();
    let (manifest, mut all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Setup an APPROVED task
    let t_id = "S0001-B001-T03".to_string();
    let t_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T03.md");
    std::fs::create_dir_all(t_path.parent().unwrap()).unwrap();
    let t = Task {
        id: "T03".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Task 3".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    std::fs::write(&t_path, t.to_markdown()).unwrap();

    all_tasks.insert(
        t_id.clone(),
        TaskContext {
            task: t,
            path: t_path.clone(),
            specification_id: "S0001".to_string(),
        },
    );

    // Update manifest on disk for read_task to see it
    let mut manifest_on_disk = manifest.clone();
    manifest_on_disk.specifications[0].blueprints[0]
        .tasks
        .push(TaskEntry {
            id: "T03".to_string(),
            title: "Task 3".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        });
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest_on_disk).unwrap(),
    )
    .unwrap();

    resolver_map.insert(
        t_id.clone(),
        ResolverTask {
            id: "T03".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec![],
            blocks: vec![],
            specification: "S0001".to_string(),
            blueprint: "B001".to_string(),
        },
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new(""); // Empty reader should work because it's autonomous
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Success);

    // Verify Integrator was spawned
    let spawned = executor.spawned_configs();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].persona_name, "integrator");
    assert_eq!(spawned[0].global_id, Some(t_id));
}

#[tokio::test]
async fn test_dispatch_prioritizes_approved_over_ready() {
    let tmp = tempdir().unwrap();
    let (manifest, mut all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Task 1 is READY (from setup_registry)
    // Add Task 3 as APPROVED
    let t3_id = "S0001-B001-T03".to_string();
    let t3_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T03.md");
    std::fs::create_dir_all(t3_path.parent().unwrap()).unwrap();
    let t3 = Task {
        id: "T03".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Task 3".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    std::fs::write(&t3_path, t3.to_markdown()).unwrap();

    all_tasks.insert(
        t3_id.clone(),
        TaskContext {
            task: t3,
            path: t3_path.clone(),
            specification_id: "S0001".to_string(),
        },
    );

    // Update manifest on disk for read_task to see it
    let mut manifest_on_disk = manifest.clone();
    manifest_on_disk.specifications[0].blueprints[0]
        .tasks
        .push(TaskEntry {
            id: "T03".to_string(),
            title: "Task 3".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        });
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest_on_disk).unwrap(),
    )
    .unwrap();

    resolver_map.insert(
        t3_id.clone(),
        ResolverTask {
            id: "T03".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec![],
            blocks: vec![],
            specification: "S0001".to_string(),
            blueprint: "B001".to_string(),
        },
    );

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Success);

    // Verify Task 3 (APPROVED) was spawned first, not Task 1 (READY)
    let spawned = executor.spawned_configs();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].persona_name, "integrator");
    assert_eq!(spawned[0].global_id, Some(t3_id.clone()));
}

#[tokio::test]
async fn test_dispatch_prioritizes_approved_over_review() {
    let tmp = tempdir().unwrap();
    let (manifest, mut all_tasks, mut resolver_map) = setup_registry(tmp.path());

    // Task 1 (READY) from setup_registry

    // Add Task 2 as REVIEW
    let t2_id = "S0001-B001-T02".to_string();
    let t2_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
    std::fs::create_dir_all(t2_path.parent().unwrap()).unwrap();
    let t2 = Task {
        id: "T02".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Task 2".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    std::fs::write(&t2_path, t2.to_markdown()).unwrap();
    all_tasks.insert(
        t2_id.clone(),
        TaskContext {
            task: t2,
            path: t2_path.clone(),
            specification_id: "S0001".to_string(),
        },
    );
    resolver_map.get_mut(&t2_id).unwrap().status = TaskStatus::Review;

    // Add Task 3 as APPROVED
    let t3_id = "S0001-B001-T03".to_string();
    let t3_path = tmp
        .path()
        .join("forge/registry/specifications/S0001/blueprints/B001/tasks/T03.md");
    let t3 = Task {
        id: "T03".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Task 3".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    std::fs::write(&t3_path, t3.to_markdown()).unwrap();
    all_tasks.insert(
        t3_id.clone(),
        TaskContext {
            task: t3,
            path: t3_path.clone(),
            specification_id: "S0001".to_string(),
        },
    );
    resolver_map.insert(
        t3_id.clone(),
        ResolverTask {
            id: "T03".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec![],
            blocks: vec![],
            specification: "S0001".to_string(),
            blueprint: "B001".to_string(),
        },
    );

    // Update manifest on disk
    let mut manifest_on_disk = manifest.clone();
    manifest_on_disk.specifications[0].blueprints[0].tasks[1].status = TaskStatus::Review;
    manifest_on_disk.specifications[0].blueprints[0]
        .tasks
        .push(TaskEntry {
            id: "T03".to_string(),
            title: "Task 3".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        });
    std::fs::write(
        tmp.path().join("forge/registry/manifest.json"),
        serde_json::to_string(&manifest_on_disk).unwrap(),
    )
    .unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher =
        Dispatcher::new(&executor, tmp.path(), &mut writer, &mut reader, shutdown_rx);

    let result = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map, None)
        .await
        .unwrap();

    assert_eq!(result.unwrap().1, WorkerResult::Success);

    // Verify Task 3 (APPROVED) was spawned first, not Task 2 (REVIEW)
    let spawned = executor.spawned_configs();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].persona_name, "integrator");
    assert_eq!(spawned[0].global_id, Some(t3_id));
}
