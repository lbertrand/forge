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
    }
}

mod when_executing_with_antigravity {
    use super::*;

    #[tokio::test]
    async fn should_pass_correct_non_interactive_flags() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        setup_mock_agy(project_path, 0);

        // Set FORGE_MODEL to test environment mapping
        unsafe {
            std::env::set_var("FORGE_MODEL", "agy-test-model");
            // Ensure gemini doesn't interfere if it's preferred
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let executor = RealExecutor;
        let config = create_test_config(project_path, false);

        let executed_process = executor
            .start(config)
            .await
            .expect("Failed to start process");
        let _ = executed_process
            .exit_status
            .await
            .expect("Failed to get exit status");

        let antigravity_arguments = fs::read_to_string(project_path.join("agy_args.log"))
            .expect("Failed to read agy_args.log");
        let antigravity_environment = fs::read_to_string(project_path.join("agy_env.log"))
            .expect("Failed to read agy_env.log");

        assert!(
            antigravity_arguments.contains("--dangerously-skip-permissions"),
            "Missing --dangerously-skip-permissions"
        );
        assert!(antigravity_arguments.contains("--print"), "Missing --print");
        assert!(
            antigravity_environment.contains("ANTIGRAVITY_MODEL=agy-test-model"),
            "Missing ANTIGRAVITY_MODEL in env"
        );

        // Cleanup
        unsafe {
            std::env::remove_var("FORGE_MODEL");
        }
    }

    #[tokio::test]
    async fn should_prioritize_antigravity_provider_over_gemini_in_dual_discovery() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        // Setup BOTH mocks without forcing either
        let gemini_path = crate::commands::work::worker::tests::setup_mock_cli_ext(
            project_path,
            "gemini",
            0,
            false,
        );
        let agy_path =
            crate::commands::work::worker::tests::setup_mock_cli_ext(project_path, "agy", 0, false);

        // Verify both exist
        assert!(gemini_path.exists());
        assert!(agy_path.exists());

        // We want to verify that discovery picks 'agy' even if 'gemini' is also there
        // without forcing it via FORGE_FORCE_CLI
        unsafe {
            std::env::remove_var("FORGE_FORCE_CLI");
        }

        let executor = RealExecutor;
        let config = create_test_config(project_path, false);

        let executed_process = executor
            .start(config)
            .await
            .expect("Failed to start process");
        let _ = executed_process
            .exit_status
            .await
            .expect("Failed to get exit status");

        // Check that 'agy' was the one called
        assert!(
            project_path.join("agy_args.log").exists(),
            "agy should have been called"
        );
        // 'gemini' should NOT have been called because 'agy' has priority
        assert!(
            !project_path.join("gemini_args.log").exists(),
            "gemini should NOT have been called"
        );

        // Cleanup
        unsafe {
            std::env::remove_var("FORGE_AGY_BINARY");
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn should_validate_required_flags_in_mock() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        // Setup agy mock
        let agy_path = setup_mock_agy(project_path, 0);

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
    async fn should_validate_environment_model_mapping_in_mock() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        // Setup agy mock
        let agy_path = setup_mock_agy(project_path, 0);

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
    async fn should_pass_correct_interactive_flags() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        setup_mock_agy(project_path, 0);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let executor = RealExecutor;
        let config = create_test_config(project_path, true);

        let executed_process = executor
            .start(config)
            .await
            .expect("Failed to start process");
        let _ = executed_process
            .exit_status
            .await
            .expect("Failed to get exit status");

        let antigravity_arguments = fs::read_to_string(project_path.join("agy_args.log"))
            .expect("Failed to read agy_args.log");

        assert!(
            antigravity_arguments.contains("--log-file /dev/stderr"),
            "Missing --log-file /dev/stderr"
        );
        assert!(
            antigravity_arguments.contains("--prompt-interactive"),
            "Missing --prompt-interactive"
        );
    }
}
