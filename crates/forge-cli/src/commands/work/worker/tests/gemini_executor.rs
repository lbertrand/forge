use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use crate::commands::work::worker::tests::setup_mock_gemini;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn create_test_config(path: &Path, is_interactive: bool) -> SpawnConfig<'_> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: Some("T01"),
        global_id: Some("S0017-B001-T01"),
        specification_id: Some("S0017"),
        blueprint_id: Some("B001"),
        persona_name: "smith",
        is_interactive,
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        facility_context_path: None,
        manifest_path: None,
    }
}

#[tokio::test]
async fn test_gemini_executor_non_interactive_flags() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 0);

    // Set FORGE_MODEL to test environment mapping
    unsafe {
        std::env::set_var("FORGE_MODEL", "gemini-test-model");
        // Ensure agy doesn't interfere, focus on gemini
        std::env::remove_var("FORGE_AGY_BINARY");
    }

    let executor = RealExecutor;
    let config = create_test_config(path, false);

    let process = executor
        .start(config)
        .await
        .expect("Failed to start process");
    let _ = process
        .exit_status
        .await
        .expect("Failed to get exit status");

    // This will fail because current setup_mock_gemini doesn't write this file
    let args = fs::read_to_string(path.join("gemini_args.log")).expect("Failed to read gemini_args.log");
    
    assert!(args.contains("-m gemini-test-model"), "Missing -m <model>");
    assert!(args.contains("--skip-trust"), "Missing --skip-trust");
    assert!(args.contains("-p"), "Missing -p");
    assert!(args.contains("-y"), "Missing -y");

    // Cleanup
    unsafe {
        std::env::remove_var("FORGE_MODEL");
    }
}

#[tokio::test]
async fn test_gemini_executor_interactive_flags() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 0);

    unsafe {
        std::env::set_var("FORGE_MODEL", "gemini-test-model");
        std::env::remove_var("FORGE_AGY_BINARY");
    }

    let executor = RealExecutor;
    let config = create_test_config(path, true);

    let process = executor
        .start(config)
        .await
        .expect("Failed to start process");
    let _ = process
        .exit_status
        .await
        .expect("Failed to get exit status");

    // This will fail because current setup_mock_gemini doesn't write this file
    let args = fs::read_to_string(path.join("gemini_args.log")).expect("Failed to read gemini_args.log");

    assert!(args.contains("-m gemini-test-model"), "Missing -m <model>");
    assert!(args.contains("-i"), "Missing -i");
    assert!(!args.contains("-p"), "Should not contain -p in interactive mode");
    assert!(!args.contains("-y"), "Should not contain -y in interactive mode");

    // Cleanup
    unsafe {
        std::env::remove_var("FORGE_MODEL");
    }
}
