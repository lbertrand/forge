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
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
        facility_context_path: None,
        manifest_path: None,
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

