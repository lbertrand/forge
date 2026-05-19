use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_stuck_missing_file() {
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
        status: TaskStatus::Stuck,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Stuck;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut writer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");
    let executor = MockExecutor::new(true);

    std::fs::remove_file(&task_path).unwrap();

    let _ = run_with_writer_inner(&executor, path, &mut writer, reader, shutdown_rx).await;
}

#[tokio::test]
async fn test_orchestrator_dead_letter_missing_file() {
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
        status: TaskStatus::DeadLetter,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut writer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");
    let executor = MockExecutor::new(true);

    std::fs::remove_file(&task_path).unwrap();

    let _ = run_with_writer_inner(&executor, path, &mut writer, reader, shutdown_rx).await;
}
