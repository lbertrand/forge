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
    }
}

#[tokio::test]
async fn test_mock_executor_success() {
    let executor = MockExecutor::new(true);
    let path = Path::new(".");
    let config = create_test_config(path);

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());
    assert_eq!(executor.call_count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn test_mock_executor_failure() {
    let executor = MockExecutor::with_error("Injected failure");
    let path = Path::new(".");
    let config = create_test_config(path);

    let result = executor.start(config).await;
    assert!(result.is_err());
    assert_eq!(result.err().unwrap().to_string(), "Injected failure");
}

#[tokio::test]
async fn test_mock_executor_delay() {
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
    let path = Path::new(".");
    let config = create_test_config(path);

    let process = executor.start(config).await.unwrap();
    let start = std::time::Instant::now();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());
    assert!(start.elapsed() >= std::time::Duration::from_millis(100));
}

#[tokio::test]
async fn test_real_executor_success() {
    use crate::commands::work::worker::executor::RealExecutor;
    use crate::commands::work::worker::tests::setup_mock_gemini;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 0);

    let executor = RealExecutor;
    let config = create_test_config(path);

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_real_executor_failure() {
    use crate::commands::work::worker::executor::RealExecutor;
    use crate::commands::work::worker::tests::setup_mock_gemini;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 1);

    let executor = RealExecutor;
    let config = create_test_config(path);

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());
    assert!(!result.unwrap().success());
}

#[tokio::test]
async fn test_real_executor_isolation_failure() {
    use crate::commands::work::worker::executor::RealExecutor;
    use forge_core::test_utils::SERIAL_TEST;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let executor = RealExecutor;
    let path = Path::new(".");
    let config = create_test_config(path);

    let result = executor.start(config).await;
    assert!(result.is_err());
    let err_msg = result.err().unwrap().to_string();
    assert!(err_msg.contains("Test isolation violation"));
}

#[tokio::test]
async fn test_real_executor_env_isolation_failure() {
    use crate::commands::work::worker::executor::RealExecutor;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let isolated_path = dir.path();
    let config = create_test_config(isolated_path);

    // Set FORGE_ROOT to production root (which is ".")
    unsafe {
        std::env::set_var("FORGE_ROOT", ".");
    }

    let executor = RealExecutor;
    let result = executor.start(config).await;

    // Clean up environment variable
    unsafe {
        std::env::remove_var("FORGE_ROOT");
    }

    assert!(result.is_err());
    let err_msg = result.err().unwrap().to_string();
    assert!(err_msg.contains("Test isolation violation"));
}

#[tokio::test]
async fn test_new_registry_interaction_isolation() {
    use crate::commands::work::worker::executor::RealExecutor;
    use crate::commands::work::worker::tests::setup_mock_gemini;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    // GIVEN a new test is written
    let dir = tempdir().unwrap();
    let isolated_path = dir.path().to_path_buf();

    // WHEN it interacts with the registry
    // Set FORGE_ROOT to that directory
    unsafe {
        std::env::set_var("FORGE_ROOT", &isolated_path);
    }

    // Set up mock gemini / registry structure in the tempdir
    setup_mock_gemini(&isolated_path, 0);

    let task_id = "T01";
    let spec_id = "S0001";
    let bp_id = "B001";

    let reg_task_dir = isolated_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    std::fs::create_dir_all(&reg_task_dir).unwrap();
    let task_path = reg_task_dir.join(format!("{}.md", task_id));

    let task = forge_core::registry::Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        title: "Test Task".to_string(),
        ears_requirements: vec!["Requirement 1".to_string()],
        ..Default::default()
    };
    std::fs::write(&task_path, task.to_markdown()).unwrap();

    // Interact with registry: read task
    let read_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(read_task.id, "T01");

    // THEN it MUST use a tempdir and set FORGE_ROOT to that directory.
    // Verify that RealExecutor successfully runs (since FORGE_ROOT is isolated)
    let executor = RealExecutor;
    let config = create_test_config(&isolated_path);

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());

    // Clean up
    unsafe {
        std::env::remove_var("FORGE_ROOT");
    }
}

#[tokio::test]
async fn test_sandboxed_executor_success() {
    use crate::commands::work::worker::executor::SandboxedExecutor;
    use crate::commands::work::worker::tests::setup_mock_gemini;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 0);

    // Setup minimum registry structure so read_manifest works inside start()
    let manifest_path = path.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    std::fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path);

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_sandboxed_executor_failure() {
    use crate::commands::work::worker::executor::SandboxedExecutor;
    use crate::commands::work::worker::tests::setup_mock_gemini;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path();
    setup_mock_gemini(path, 1);

    let manifest_path = path.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    std::fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path);

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    assert!(result.is_ok());
    assert!(!result.unwrap().success());
}

#[tokio::test]
async fn test_sandboxed_executor_isolation_failure() {
    use crate::commands::work::worker::executor::SandboxedExecutor;
    use forge_core::test_utils::SERIAL_TEST;

    let _guard = SERIAL_TEST.lock().await.unwrap();

    let executor = SandboxedExecutor;
    let path = Path::new(".");
    let config = create_test_config(path);

    let result = executor.start(config).await;
    assert!(result.is_err());
    let err_msg = result.err().unwrap().to_string();
    assert!(err_msg.contains("Test isolation violation"));
}
