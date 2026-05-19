use crate::commands::work::orchestrator::TaskContext;
use crate::commands::work::orchestrator::dispatcher::Dispatcher;
use crate::commands::work::worker::MockExecutor;
use forge_core::pure::graph_solver::ResolverTask;
use forge_core::registry::{self, Task, TaskStatus};
use std::collections::HashMap;
use std::io::{Cursor, Write};
use tempfile::tempdir;
use tokio::sync::watch;

struct FailingWriter;
impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("Forced write error"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("Forced flush error"))
    }
}

#[tokio::test]
async fn test_dispatcher_writeln_failures_comprehensive() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    // Setup registry
    let registry_dir = root.join("forge/registry");
    std::fs::create_dir_all(&registry_dir).unwrap();
    let manifest_path = registry_dir.join("manifest.json");
    let manifest_content = r#"{"project":"T","version":"1","specifications":[]}"#;
    std::fs::write(&manifest_path, manifest_content).unwrap();
    let manifest = registry::read_manifest(&manifest_path).unwrap();

    let executor = MockExecutor::new(true);
    let mut writer = FailingWriter;
    let mut reader = Cursor::new("y\n");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    // Case 1: Task disappeared in Proposed loop
    let mut all_tasks = HashMap::new();
    let task_path = root.join("missing.md");
    let t1 = Task {
        id: "T1".to_string(),
        status: TaskStatus::Proposed,
        ..Task::default()
    };

    all_tasks.insert(
        "S1-B1-T1".to_string(),
        TaskContext {
            task: t1,
            path: task_path.clone(),
            blueprint_path: root.join("B1.md"),
            specification_path: root.join("S1.md"),
            vision_path: None,
            specification_id: "S1".into(),
        },
    );
    let mut resolver_map = HashMap::new();
    resolver_map.insert(
        "S1-B1-T1".to_string(),
        ResolverTask {
            id: "T1".into(),
            status: TaskStatus::Proposed,
            depends_on: vec![],
            blocks: vec![],
            specification: "S1".into(),
            blueprint: "B1".into(),
        },
    );

    let mut dispatcher = Dispatcher::new(
        &executor,
        root,
        &mut writer,
        &mut reader,
        shutdown_rx.clone(),
    );
    let res = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await;
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Forced write error"));

    // Case 2: Task disappeared in Review loop
    resolver_map.get_mut("S1-B1-T1").unwrap().status = TaskStatus::Review;
    let res = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await;
    assert!(res.is_err());

    // Case 3: Task disappeared in Ready loop
    resolver_map.get_mut("S1-B1-T1").unwrap().status = TaskStatus::Ready;
    let res = dispatcher
        .dispatch(&manifest, &all_tasks, &resolver_map)
        .await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_dispatcher_shutdown_false_positive() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let manifest = registry::Manifest {
        project: "T".into(),
        version: "1".into(),
        ..registry::Manifest::default()
    };

    let executor = MockExecutor::new(true);
    let mut writer = Vec::new();
    let mut reader = Cursor::new("");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut dispatcher = Dispatcher::new(&executor, root, &mut writer, &mut reader, shutdown_rx);

    let res = dispatcher
        .dispatch(&manifest, &HashMap::new(), &HashMap::new())
        .await
        .unwrap();
    assert!(res.is_none());
}
