use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_in_flight_robustness_dispatcher() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");

    // Clean up untracked tasks from setup_test_hierarchy to avoid SyncTool inconsistencies
    if b_dir.exists() {
        let _ = std::fs::remove_dir_all(&b_dir);
    }
    fs::create_dir_all(&b_dir).unwrap();

    let task3_path = b_dir.join("T03.md");
    let task3 = registry::Task {
        id: "T03".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task3_path, &task3, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

    // Clear out T01/T02 from setup_test_hierarchy
    manifest.specifications[0].blueprints[0].tasks.clear();

    manifest.specifications[0].blueprints[0].tasks.push(
        forge_core::registry::manifest::TaskEntry {
            id: "T03".to_string(),
            title: "T3".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        },
    );
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let t3_path = task3_path.clone();

    tokio::spawn(async move {
        // Wait for the loop to start
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        // Delete T03.md after pre-flight but before it's processed in the loop
        let _ = std::fs::remove_file(&t3_path);

        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    if let Err(e) = &result {
        println!("ERROR: {:?}", e);
    }
    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight"));
}
