use super::*;
use crate::commands::work::orchestrator::run_with_writer;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_idle_no_tasks() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let mut buffer = Vec::new();
    let result = run_with_writer(path, false, false, 1, 50, &mut buffer).await;
    assert!(result.is_ok());
    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Facility IDLE"));
}
