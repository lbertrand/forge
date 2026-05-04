use crate::commands::work::worker::executor::{AgentExecutor, MockExecutor, SpawnConfig};
use std::path::Path;
use std::sync::atomic::Ordering;
use tokio::sync::watch;

fn create_test_config(path: &Path) -> SpawnConfig<'_> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: "T01",
        global_id: "S0001-B001-T01",
        specification_id: "S0001",
        blueprint_id: "B001",
        persona_name: "smith",
        extra_instruction: None,
        timeout_minutes: None,
        task_path: None,
        blueprint_path: None,
        specification_path: None,
        vision_path: None,
    }
}

#[tokio::test]
async fn test_mock_executor_success() {
    let (_tx, rx) = watch::channel(false);
    let executor = MockExecutor::new(true);
    let path = Path::new(".");
    let config = create_test_config(path);

    let result = executor.spawn(config, rx).await;
    assert!(result.is_ok());
    assert_eq!(executor.call_count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn test_mock_executor_failure() {
    let (_tx, rx) = watch::channel(false);
    let executor = MockExecutor::with_error("Injected failure");
    let path = Path::new(".");
    let config = create_test_config(path);

    let result = executor.spawn(config, rx).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "Injected failure");
}

#[tokio::test]
async fn test_mock_executor_shutdown() {
    let (tx, rx) = watch::channel(false);
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(200));
    let path = Path::new(".");
    let config = create_test_config(path);

    let spawn_task = executor.spawn(config, rx);
    let signal_task = async {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        tx.send(true).unwrap();
    };

    let (res, _) = tokio::join!(spawn_task, signal_task);

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "Shutdown requested by user");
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

    let (_tx, rx) = watch::channel(false);
    let executor = RealExecutor;
    let config = create_test_config(path);

    let result = executor.spawn(config, rx).await;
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

    let (_tx, rx) = watch::channel(false);
    let executor = RealExecutor;
    let config = create_test_config(path);

    let result = executor.spawn(config, rx).await;
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("exited with status")
    );
}

#[test]
fn test_process_log_line_basic() {
    use crate::commands::work::worker::executor::process_log_line;
    use tempfile::tempfile;

    let mut log_file = tempfile().unwrap();
    let mut suppressing_error = false;

    process_log_line(
        "Hello World",
        &mut log_file,
        "SMITH",
        "S0015-B001-T03",
        &mut suppressing_error,
    );
    assert!(!suppressing_error);
}

#[test]
fn test_process_log_line_suppression() {
    use crate::commands::work::worker::executor::process_log_line;
    use tempfile::tempfile;

    let mut log_file = tempfile().unwrap();
    let mut suppressing_error = false;

    // Trigger suppression
    process_log_line(
        "Retrying with backoff... GaxiosError: 500",
        &mut log_file,
        "SMITH",
        "S0015-B001-T03",
        &mut suppressing_error,
    );
    assert!(suppressing_error);

    // Verify it stays suppressed for dumped content
    process_log_line(
        "  some dumped data",
        &mut log_file,
        "SMITH",
        "S0015-B001-T03",
        &mut suppressing_error,
    );
    assert!(suppressing_error);

    // Verify it recovers
    process_log_line(
        "normal line",
        &mut log_file,
        "SMITH",
        "S0015-B001-T03",
        &mut suppressing_error,
    );
    assert!(!suppressing_error);
}

#[test]
fn test_process_log_line_filtering() {
    use crate::commands::work::worker::executor::process_log_line;
    use tempfile::tempfile;

    let mut log_file = tempfile().unwrap();
    let mut suppressing_error = false;

    // These should be ignored (no crash, but they don't print/change state much in a way we easily assert here without mocking println)
    process_log_line(
        "yolo mode active",
        &mut log_file,
        "SMITH",
        "S0015-B001-T03",
        &mut suppressing_error,
    );
    process_log_line(
        "executing tool: write_file",
        &mut log_file,
        "SMITH",
        "S0015-B001-T03",
        &mut suppressing_error,
    );
}
