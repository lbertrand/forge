use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

use crate::commands::work::tests::setup_test_repo;

#[tokio::test]
async fn test_orchestrator_cleans_up_deprecated_task() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let global_id = "S0001-B001-T01";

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

    // Update manifest: T01 as Deprecated
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
    println!(
        "DEBUG MANIFEST: {}",
        std::fs::read_to_string(&manifest_path).unwrap()
    );

    // Use real workspace manager to provision a worktree
    let ws_manager = forge_core::workspace_manager::WorkspaceManager::new(path.clone());
    let workspace_path = ws_manager.provision_workspace(global_id).unwrap();
    let task_runtime_dir = path.join("forge/.runtime/tasks").join(global_id);
    fs::create_dir_all(&task_runtime_dir).unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"n\n");
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    if let Err(e) = &result {
        println!("DEBUG ERROR: {:?}", e);
    }
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    println!("DEBUG OUTPUT: '{}'", output);
    assert!(output.contains("Cleaning up DEPRECATED task"));

    // Verify cleanup
    assert!(!workspace_path.exists());
    assert!(!task_runtime_dir.exists());
}
