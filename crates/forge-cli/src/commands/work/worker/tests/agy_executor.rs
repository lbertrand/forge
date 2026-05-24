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
async fn test_dual_cli_discovery_priority() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();

    // Setup BOTH mocks without forcing either
    let gemini_path =
        crate::commands::work::worker::tests::setup_mock_cli_ext(path, "gemini", 0, false);
    let agy_path = crate::commands::work::worker::tests::setup_mock_cli_ext(path, "agy", 0, false);

    // Verify both exist
    assert!(gemini_path.exists());
    assert!(agy_path.exists());

    // We want to verify that discovery picks 'agy' even if 'gemini' is also there
    // without forcing it via FORGE_FORCE_CLI
    unsafe {
        std::env::remove_var("FORGE_FORCE_CLI");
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

    // Check that 'agy' was the one called
    assert!(
        path.join("agy_args.log").exists(),
        "agy should have been called"
    );
    // 'gemini' should NOT have been called because 'agy' has priority
    assert!(
        !path.join("gemini_args.log").exists(),
        "gemini should NOT have been called"
    );

    // Cleanup
    unsafe {
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_mock_flag_validation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();

    // Setup agy mock
    let agy_path = crate::commands::work::worker::tests::setup_mock_agy(path, 0);

    // Test calling agy mock WITHOUT --dangerously-skip-permissions in non-interactive mode
    let output = std::process::Command::new(&agy_path)
        .arg("--log-file")
        .arg("/dev/stderr")
        .arg("--print")
        .arg("some prompt")
        .output()
        .expect("Failed to execute mock");

    assert!(
        !output.status.success(),
        "Mock should have failed without --dangerously-skip-permissions"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ERROR: agy requires --dangerously-skip-permissions"));

    // Test calling agy mock WITH correct flags
    let output = std::process::Command::new(&agy_path)
        .arg("--log-file")
        .arg("/dev/stderr")
        .arg("--dangerously-skip-permissions")
        .arg("--print")
        .arg("some prompt")
        .output()
        .expect("Failed to execute mock");

    assert!(
        output.status.success(),
        "Mock should have succeeded with correct flags"
    );
}

#[tokio::test]
async fn test_agy_mock_env_mapping_validation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();

    // Setup agy mock
    let agy_path = crate::commands::work::worker::tests::setup_mock_agy(path, 0);

    // Test with mismatched FORGE_MODEL and ANTIGRAVITY_MODEL
    let output = std::process::Command::new(&agy_path)
        .arg("--log-file")
        .arg("/dev/stderr")
        .arg("--dangerously-skip-permissions")
        .arg("--print")
        .arg("some prompt")
        .env("FORGE_MODEL", "model-a")
        .env("ANTIGRAVITY_MODEL", "model-b")
        .output()
        .expect("Failed to execute mock");

    assert!(
        !output.status.success(),
        "Mock should have failed with mismatched environment models"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ERROR: ANTIGRAVITY_MODEL not set correctly"));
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
        args.contains("--log-file /dev/stderr"),
        "Missing --log-file /dev/stderr"
    );
    assert!(
        args.contains("--prompt-interactive"),
        "Missing --prompt-interactive"
    );
}
