use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use crate::commands::work::worker::tests::setup_mock_agy;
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
async fn test_agy_executor_non_interactive_flags() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_agy(path, 0);

    // Set FORGE_MODEL to test environment mapping
    unsafe {
        std::env::set_var("FORGE_MODEL", "agy-test-model");
        // Ensure gemini doesn't interfere if it's preferred
        std::env::remove_var("FORGE_GEMINI_BINARY");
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

    let args = fs::read_to_string(path.join("agy_args.log")).expect("Failed to read agy_args.log");
    let env = fs::read_to_string(path.join("agy_env.log")).expect("Failed to read agy_env.log");

    assert!(
        args.contains("--dangerously-skip-permissions"),
        "Missing --dangerously-skip-permissions"
    );
    assert!(args.contains("--print"), "Missing --print");
    assert!(
        env.contains("ANTIGRAVITY_MODEL=agy-test-model"),
        "Missing ANTIGRAVITY_MODEL in env"
    );

    // Cleanup
    unsafe {
        std::env::remove_var("FORGE_MODEL");
    }
}

#[tokio::test]
async fn test_agy_executor_interactive_flags() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_agy(path, 0);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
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

    let args = fs::read_to_string(path.join("agy_args.log")).expect("Failed to read agy_args.log");

    assert!(
        args.contains("--prompt-interactive"),
        "Missing --prompt-interactive"
    );
}
