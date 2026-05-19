use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::MockExecutor;
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_fails_on_corrupted_manifest() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);

    // Corrupt the manifest
    let manifest_path = path.join("forge/registry/manifest.json");
    std::fs::write(&manifest_path, "{ invalid json").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"n\n");
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    assert!(result.is_err());
}
