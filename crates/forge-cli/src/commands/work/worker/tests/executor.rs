use crate::commands::work::worker::executor::{AgentExecutor, MockExecutor, SpawnConfig};
use std::path::Path;
use std::sync::atomic::Ordering;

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
        model: None,
        effort: None,
    }
}

async fn await_with_timeout(
    process: crate::commands::work::worker::executor::AgentProcess,
) -> Result<std::process::ExitStatus, anyhow::Error> {
    tokio::time::timeout(std::time::Duration::from_secs(5), process.exit_status)
        .await
        .map_err(|_| anyhow::anyhow!("Test process execution timed out after 5s"))?
        .map_err(|e| anyhow::anyhow!(e))?
}

mod when_using_mock_executor {
    use super::*;

    #[tokio::test]
    async fn should_succeed_when_start_configured_normally() {
        let executor = MockExecutor::new(true);
        let project_path = Path::new(".");
        let config = create_test_config(project_path);

        let executed_process = executor.start(config).await.unwrap();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());
        assert_eq!(executor.call_count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn should_fail_when_start_configured_with_error() {
        let executor = MockExecutor::with_error("Injected failure");
        let project_path = Path::new(".");
        let config = create_test_config(project_path);

        let execution_result = executor.start(config).await;
        assert!(execution_result.is_err());
        assert_eq!(
            execution_result.err().unwrap().to_string(),
            "Injected failure"
        );
    }

    #[tokio::test]
    async fn should_delay_exit_status_when_delay_configured() {
        let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
        let project_path = Path::new(".");
        let config = create_test_config(project_path);

        let executed_process = executor.start(config).await.unwrap();
        let start_time = std::time::Instant::now();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());
        assert!(start_time.elapsed() >= std::time::Duration::from_millis(100));
    }
}

mod when_using_real_executor {
    use super::*;
    use crate::commands::work::worker::executor::RealExecutor;
    use crate::commands::work::worker::tests::setup_mock_cli_provider;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_succeed_when_underlying_process_succeeds() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        setup_mock_cli_provider(project_path, 0);

        let executor = RealExecutor;
        let config = create_test_config(project_path);

        let executed_process = executor.start(config).await.unwrap();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());
    }

    #[tokio::test]
    async fn should_fail_when_underlying_process_fails() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        setup_mock_cli_provider(project_path, 1);

        let executor = RealExecutor;
        let config = create_test_config(project_path);

        let executed_process = executor.start(config).await.unwrap();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());
        assert!(!execution_result.unwrap().success());
    }

    #[tokio::test]
    async fn should_enforce_cwd_isolation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let executor = RealExecutor;
        let project_path = Path::new(".");
        let config = create_test_config(project_path);

        let execution_result = executor.start(config).await;
        assert!(execution_result.is_err());
        let error_message = execution_result.err().unwrap().to_string();
        assert!(error_message.contains("Test isolation violation"));
    }

    #[tokio::test]
    async fn should_enforce_environment_variable_isolation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let isolated_project_path = temp_dir.path();
        let config = create_test_config(isolated_project_path);

        // Set FORGE_ROOT to production root (which is ".")
        unsafe {
            std::env::set_var("FORGE_ROOT", ".");
        }

        let executor = RealExecutor;
        let execution_result = executor.start(config).await;

        // Clean up environment variable
        unsafe {
            std::env::remove_var("FORGE_ROOT");
        }

        assert!(execution_result.is_err());
        let error_message = execution_result.err().unwrap().to_string();
        assert!(error_message.contains("Test isolation violation"));
    }

    #[tokio::test]
    async fn should_allow_interaction_with_isolated_registry() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        // GIVEN a new test is written
        let temp_dir = tempdir().unwrap();
        let isolated_project_path = temp_dir.path().to_path_buf();

        // WHEN it interacts with the registry
        // Set FORGE_ROOT to that directory
        unsafe {
            std::env::set_var("FORGE_ROOT", &isolated_project_path);
        }

        // Set up mock gemini / registry structure in the tempdir
        setup_mock_cli_provider(&isolated_project_path, 0);

        let task_id = "T01";
        let specification_id = "S0001";
        let blueprint_id = "B001";

        let registry_task_dir = isolated_project_path.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks",
            specification_id, blueprint_id
        ));
        std::fs::create_dir_all(&registry_task_dir).unwrap();
        let registry_task_path = registry_task_dir.join(format!("{}.md", task_id));

        let task = forge_core::registry::Task {
            id: task_id.to_string(),
            blueprint: blueprint_id.to_string(),
            specification: specification_id.to_string(),
            title: "Test Task".to_string(),
            ears_requirements: vec!["Requirement 1".to_string()],
            ..Default::default()
        };
        std::fs::write(&registry_task_path, task.to_markdown()).unwrap();

        // Interact with registry: read task
        let read_task = forge_core::registry::read_task(&registry_task_path).unwrap();
        assert_eq!(read_task.id, "T01");

        // THEN it MUST use a tempdir and set FORGE_ROOT to that directory.
        // Verify that RealExecutor successfully runs (since FORGE_ROOT is isolated)
        let executor = RealExecutor;
        let config = create_test_config(&isolated_project_path);

        let executed_process = executor.start(config).await.unwrap();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());

        // Clean up
        unsafe {
            std::env::remove_var("FORGE_ROOT");
        }
    }
}

mod when_using_sandboxed_executor {
    use super::*;
    use crate::commands::work::worker::executor::SandboxedExecutor;
    use crate::commands::work::worker::tests::setup_mock_cli_provider;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_succeed_when_underlying_process_succeeds() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        setup_mock_cli_provider(project_path, 0);

        // Setup minimum registry structure so read_manifest works inside start()
        let manifest_path = project_path.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        std::fs::write(
            &manifest_path,
            r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
        )
        .unwrap();

        let executor = SandboxedExecutor;
        let config = create_test_config(project_path);

        let executed_process = executor.start(config).await.unwrap();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());
    }

    #[tokio::test]
    async fn should_fail_when_underlying_process_fails() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let temp_dir = tempdir().unwrap();
        let project_path = temp_dir.path();
        setup_mock_cli_provider(project_path, 1);

        let manifest_path = project_path.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        std::fs::write(
            &manifest_path,
            r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
        )
        .unwrap();

        let executor = SandboxedExecutor;
        let config = create_test_config(project_path);

        let executed_process = executor.start(config).await.unwrap();
        let execution_result = await_with_timeout(executed_process).await;
        assert!(execution_result.is_ok());
        assert!(!execution_result.unwrap().success());
    }

    #[tokio::test]
    async fn should_enforce_isolation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();

        let executor = SandboxedExecutor;
        let project_path = Path::new(".");
        let config = create_test_config(project_path);

        let execution_result = executor.start(config).await;
        assert!(execution_result.is_err());
        let error_message = execution_result.err().unwrap().to_string();
        assert!(error_message.contains("Test isolation violation"));
    }
}
