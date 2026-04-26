use super::*;
use crate::commands::work::orchestrator::{run_with_writer, run_with_writer_inner};
use forge_core::registry::{Task, write_task};
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_promotes_task() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };
    let task_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.json");
    write_task(&task_path, &task, None).unwrap();

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    // In non-interactive mode, it should promote and then process.
    // We run with FORGE_NON_INTERACTIVE=1 (set by setup_mock_gemini) to see the promotion message.
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let _ = run_with_writer_inner(path.clone(), &mut buffer, reader, shutdown_rx).await;

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Promoted 1 tasks to READY"));

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
}
