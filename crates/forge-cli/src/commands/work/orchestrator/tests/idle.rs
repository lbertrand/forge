use super::*;
use crate::commands::work::orchestrator::{run_with_writer, run_with_writer_inner};
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_idle_no_tasks() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let result = run_with_writer_inner(path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Facility IDLE"));
}
