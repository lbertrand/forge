use super::setup_test_hierarchy;
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::RealExecutor;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_logs_ears_warnings() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_repo(&path);

    // Create a specification with invalid EARS syntax
    let spec_dir = path.join("forge/registry/specifications/S0001");
    let spec_path = spec_dir.join("specification.md");
    let spec_md = "# S0001\n\n## 2. FUNCTIONAL REQUIREMENTS\n- The system shall do something without a keyword.\n";
    fs::write(&spec_path, spec_md).unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"");

    let result = run_with_writer_inner(
        &RealExecutor,
        path.clone(),
        &mut buffer,
        reader,
        shutdown_rx,
    )
    .await;

    let output = String::from_utf8_lossy(&buffer);
    assert!(result.is_ok());
    assert!(output.contains("EARS syntax warnings detected"));
    assert!(output.contains("The system shall do something without a keyword"));
}
