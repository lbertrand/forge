use crate::commands::work::worker::executor::{RealExecutor, SpawnConfig};
use forge_core::pure::model_resolution::NoopModelQuotaProvider;
use std::path::Path;
use tempfile::tempdir;

fn create_test_config(path: &Path) -> SpawnConfig<'_> {
    let mut config = SpawnConfig::new(path, path, "smith");
    config.task_id = Some("T01");
    config.global_id = Some("S0001-B001-T01");
    config.specification_id = Some("S0001");
    config.blueprint_id = Some("B001");
    config
}

mod when_building_executor_arguments {
    use super::*;

    #[tokio::test]
    async fn should_include_antigravity_flags_when_forcing_antigravity() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let executor = RealExecutor;
        let config = create_test_config(project_path);
        let executor_arguments = executor.args_with_provider(&config, &NoopModelQuotaProvider);

        assert!(executor_arguments.contains(&"--output-format".to_string()));
        assert!(executor_arguments.contains(&"stream-json".to_string()));
        assert!(executor_arguments.contains(&"--log-file".to_string()));
        assert!(
            executor_arguments
                .iter()
                .any(|arg| arg.ends_with("agent_internal.log"))
        );
        assert!(executor_arguments.contains(&"--add-dir".to_string()));
        assert!(executor_arguments.contains(&config.workspace_path.to_str().unwrap().to_string()));
        assert!(executor_arguments.contains(&"--dangerously-skip-permissions".to_string()));
        assert!(executor_arguments.contains(&"--print-timeout".to_string()));
        assert!(executor_arguments.contains(&"60m".to_string()));
        assert!(executor_arguments.contains(&"--print".to_string()));
    }

    #[tokio::test]
    async fn should_include_interactive_flags_for_antigravity() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let executor = RealExecutor;
        let mut config = create_test_config(project_path);
        config.is_interactive = true;
        let executor_arguments = executor.args_with_provider(&config, &NoopModelQuotaProvider);

        assert!(!executor_arguments.contains(&"--log-file".to_string()));
        assert!(executor_arguments.contains(&"--add-dir".to_string()));
        assert!(executor_arguments.contains(&config.workspace_path.to_str().unwrap().to_string()));
        assert!(executor_arguments.contains(&"--prompt-interactive".to_string()));
        assert!(!executor_arguments.contains(&"--dangerously-skip-permissions".to_string()));
        assert!(!executor_arguments.contains(&"--print".to_string()));
    }

    #[tokio::test]
    async fn should_use_custom_timeout_minutes() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let executor = RealExecutor;
        let mut config = create_test_config(project_path);
        config.timeout_minutes = Some(15);
        let executor_arguments = executor.args_with_provider(&config, &NoopModelQuotaProvider);

        assert!(executor_arguments.contains(&"--print-timeout".to_string()));
        assert!(executor_arguments.contains(&"15m".to_string()));
    }

    #[tokio::test]
    async fn should_omit_effort_flag_for_all_models() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let executor = RealExecutor;
        let mut config = create_test_config(project_path);
        config.model = Some("gemini-3.6-flash-high");
        config.effort = Some("high");
        let executor_arguments = executor.args_with_provider(&config, &NoopModelQuotaProvider);

        assert!(executor_arguments.contains(&"--model".to_string()));
        assert!(executor_arguments.contains(&"gemini-3.6-flash-high".to_string()));
        assert!(!executor_arguments.contains(&"--effort".to_string()));
    }
}

mod when_resolving_the_model_from_quota {
    use super::*;
    use forge_core::pure::model_resolution::ModelQuotaProvider;

    /// Yields a models list and a classification response without spawning anything.
    struct StubQuotaProvider;

    impl ModelQuotaProvider for StubQuotaProvider {
        fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
            None
        }

        fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
            Some("stub-model-a   Stub Model A\n".to_string())
        }

        fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
            Some(
                r#"{"assignments":{"smith":{"model":"stub-model-a","effort":"medium"}},"adversarial_pairing_active":false}"#
                    .to_string(),
            )
        }
    }

    #[tokio::test]
    async fn should_take_the_model_from_the_injected_provider() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let config = create_test_config(project_path);
        assert!(config.model.is_none(), "must exercise the quota branch");

        let args = RealExecutor.args_with_provider(&config, &StubQuotaProvider);

        let model_idx = args.iter().position(|a| a == "--model").expect("--model");
        assert_eq!(args[model_idx + 1], "stub-model-a");
    }

    #[tokio::test]
    async fn should_prefer_a_pinned_model_over_the_provider() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let mut config = create_test_config(project_path);
        config.model = Some("pinned-model");

        let args = RealExecutor.args_with_provider(&config, &StubQuotaProvider);

        let model_idx = args.iter().position(|a| a == "--model").expect("--model");
        assert_eq!(args[model_idx + 1], "pinned-model");
    }

    struct PanickingQuotaProvider;

    impl ModelQuotaProvider for PanickingQuotaProvider {
        fn fetch_usage_output(&self, _bin_path: &str) -> Option<String> {
            panic!("fetch_usage_output should not be called when cached matrix exists on disk");
        }

        fn fetch_models_output(&self, _bin_path: &str) -> Option<String> {
            panic!("fetch_models_output should not be called when cached matrix exists on disk");
        }

        fn execute_classification_prompt(&self, _bin_path: &str, _prompt: &str) -> Option<String> {
            panic!(
                "execute_classification_prompt should not be called when cached matrix exists on disk"
            );
        }
    }

    #[tokio::test]
    async fn should_fast_path_from_cached_matrix_file_without_reaching_provider() {
        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();

        let runtime_dir = project_path.join("forge/_runtime");
        let mut matrix = forge_core::pure::model_resolution::PersonaMatrix::default();
        matrix.assignments.insert(
            "smith".to_string(),
            forge_core::pure::model_resolution::PersonaModelConfig {
                model: "cached-fast-model".to_string(),
                effort: "medium".to_string(),
            },
        );
        matrix.write_to_file(&runtime_dir).unwrap();

        let config = create_test_config(project_path);
        let args = RealExecutor.args_with_provider(&config, &PanickingQuotaProvider);

        let model_idx = args.iter().position(|a| a == "--model").expect("--model");
        assert_eq!(args[model_idx + 1], "cached-fast-model");
    }
}
