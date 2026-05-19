use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::MockExecutor;
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_early_shutdown() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let mut buffer = Vec::new();
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");
    let executor = MockExecutor::new(true);

    // Set shutdown true before calling
    tx.send(true).unwrap();

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Shutdown requested by user"));
}
