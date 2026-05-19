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
