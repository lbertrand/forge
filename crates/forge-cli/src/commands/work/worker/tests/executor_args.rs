use crate::commands::work::worker::executor::{AgentExecutor, RealExecutor, SpawnConfig};
use forge_core::test_utils::SERIAL_TEST;
use std::path::Path;
use tempfile::tempdir;

fn create_test_config(path: &Path) -> SpawnConfig<'_> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: Some("T01"),
        global_id: Some("S0001-B001-T01"),
        specification_id: Some("S0001"),
        blueprint_id: Some("B001"),
        persona_name: "smith",
        is_interactive: false,
        extra_instruction: None,
        timeout_minutes: None,
    }
}

mod when_building_executor_arguments {
    use super::*;

    #[tokio::test]
    async fn should_include_gemini_flags_when_forcing_gemini() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        // Force Gemini
        unsafe {
            std::env::set_var("FORGE_FORCE_CLI", "gemini");
            std::env::set_var("FORGE_GEMINI_BINARY", "gemini-test");
        }

        let executor = RealExecutor;
        let config = create_test_config(project_path);
        let executor_arguments = executor.args(&config);

        assert!(executor_arguments.contains(&"--skip-trust".to_string()));
        assert!(executor_arguments.contains(&"-p".to_string()));
        assert!(executor_arguments.contains(&"-y".to_string()));
        assert!(!executor_arguments.contains(&"--log-file".to_string()));

        unsafe {
            std::env::remove_var("FORGE_FORCE_CLI");
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn should_include_antigravity_flags_when_forcing_antigravity() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        // Force Antigravity
        unsafe {
            std::env::set_var("FORGE_FORCE_CLI", "agy");
            std::env::set_var("FORGE_AGY_BINARY", "agy-test");
        }

        let executor = RealExecutor;
        let config = create_test_config(project_path);
        let executor_arguments = executor.args(&config);

        assert!(executor_arguments.contains(&"--log-file".to_string()));
        assert!(executor_arguments.contains(&"/dev/stderr".to_string()));
        assert!(executor_arguments.contains(&"--add-dir".to_string()));
        assert!(executor_arguments.contains(&config.workspace_path.to_str().unwrap().to_string()));
        assert!(executor_arguments.contains(&"--dangerously-skip-permissions".to_string()));
        assert!(executor_arguments.contains(&"--print-timeout".to_string()));
        assert!(executor_arguments.contains(&"60m".to_string()));
        assert!(executor_arguments.contains(&"--print".to_string()));
        assert!(!executor_arguments.contains(&"--skip-trust".to_string()));

        unsafe {
            std::env::remove_var("FORGE_FORCE_CLI");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_include_interactive_flags_for_antigravity() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        // Force Antigravity
        unsafe {
            std::env::set_var("FORGE_FORCE_CLI", "agy");
            std::env::set_var("FORGE_AGY_BINARY", "agy-test");
        }

        let executor = RealExecutor;
        let mut config = create_test_config(project_path);
        config.is_interactive = true;
        let executor_arguments = executor.args(&config);

        assert!(executor_arguments.contains(&"--log-file".to_string()));
        assert!(executor_arguments.contains(&"--add-dir".to_string()));
        assert!(executor_arguments.contains(&config.workspace_path.to_str().unwrap().to_string()));
        assert!(executor_arguments.contains(&"--prompt-interactive".to_string()));
        assert!(!executor_arguments.contains(&"--dangerously-skip-permissions".to_string()));
        assert!(!executor_arguments.contains(&"--print".to_string()));

        unsafe {
            std::env::remove_var("FORGE_FORCE_CLI");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_override_model_when_forge_model_is_set() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        unsafe {
            std::env::set_var("FORGE_MODEL", "my-custom-model");
            std::env::set_var("FORGE_FORCE_CLI", "gemini");
        }

        let executor = RealExecutor;
        let config = create_test_config(project_path);
        let executor_arguments = executor.args(&config);

        assert!(executor_arguments.contains(&"-m".to_string()));
        assert!(executor_arguments.contains(&"my-custom-model".to_string()));

        unsafe {
            std::env::remove_var("FORGE_MODEL");
            std::env::remove_var("FORGE_FORCE_CLI");
        }
    }

    #[tokio::test]
    async fn should_use_custom_timeout_minutes() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        unsafe {
            std::env::set_var("FORGE_FORCE_CLI", "agy");
            std::env::set_var("FORGE_AGY_BINARY", "agy-test");
        }

        let executor = RealExecutor;
        let mut config = create_test_config(project_path);
        config.timeout_minutes = Some(15);
        let executor_arguments = executor.args(&config);

        assert!(executor_arguments.contains(&"--print-timeout".to_string()));
        assert!(executor_arguments.contains(&"15m".to_string()));

        unsafe {
            std::env::remove_var("FORGE_FORCE_CLI");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }

    #[tokio::test]
    async fn should_prefer_print_timeout_environment_variable_over_config() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        unsafe {
            std::env::set_var("FORGE_FORCE_CLI", "agy");
            std::env::set_var("FORGE_AGY_BINARY", "agy-test");
            std::env::set_var("FORGE_PRINT_TIMEOUT", "45m");
        }

        let executor = RealExecutor;
        let mut config = create_test_config(project_path);
        config.timeout_minutes = Some(15); // Env variable should override this
        let executor_arguments = executor.args(&config);

        assert!(executor_arguments.contains(&"--print-timeout".to_string()));
        assert!(executor_arguments.contains(&"45m".to_string()));
        assert!(!executor_arguments.contains(&"15m".to_string()));

        unsafe {
            std::env::remove_var("FORGE_FORCE_CLI");
            std::env::remove_var("FORGE_AGY_BINARY");
            std::env::remove_var("FORGE_PRINT_TIMEOUT");
        }
    }
}
