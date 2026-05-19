use super::setup_test_hierarchy;
use crate::commands::work::orchestrator::run_with_writer_inner;
use tempfile::tempdir;

use crate::commands::work::worker::RealExecutor;

#[tokio::test]
async fn test_orchestrator_idle_no_tasks() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    // Mark the task as COMPLETED so it's not promotable
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status =
        forge_core::registry::TaskStatus::Completed;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let result = run_with_writer_inner(&RealExecutor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Facility IDLE"));
}
