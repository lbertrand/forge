use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_agents;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

use crate::commands::work::worker::RealExecutor;

#[tokio::test]
async fn test_orchestrator_aborts_on_inconsistency() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_agents(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // Manifest with a task that doesn't exist on disk
    let manifest = r#"{
        "project":"T",
        "version":"1",
        "specifications":[
            {
                "id":"S0001",
                "title":"S1",
                "blueprints":[
                    {
                        "id":"B001",
                        "title":"B1",
                        "tasks":[{"id":"T01","title":"T1"}]
                    }
                ]
            }
        ]
    }"#;
    fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

    let mut buffer: Vec<u8> = Vec::new();
    let reader = std::io::Cursor::new(b"");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result = run_with_writer_inner(
        &RealExecutor,
        path.clone(),
        &mut buffer,
        reader,
        shutdown_rx,
    )
    .await;

    assert!(result.is_err());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Registry inconsistencies detected"));
    assert!(output.contains("MISSING_FILE: Task S0001/B001/T01"));
}
