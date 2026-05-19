use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;

use crate::commands::work::tests::setup_test_repo;
use forge_core::pure::task_machine::PulsePhase;

#[tokio::test]
async fn test_orchestrator_proposed_rework() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a PROPOSED task
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let task_path = b_dir.join("T01.md");
    let task = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Update manifest: T01 as Proposed
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Set status to Proposed via pulse and set initial phase to PROPOSED
    let mut pulse = forge_core::registry::TaskPulse::default();
    let mut context = forge_core::registry::pulse::PulseContext {
        phase: PulsePhase::Proposed,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Proposed).unwrap(),
    );
    pulse.context = Some(context);
    pulse.write(&path, "S0001-B001-T01").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"r\nfix it\n"); // User requests rework
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    let output = String::from_utf8_lossy(&buffer);
    println!("DEBUG OUTPUT:\n{}", output);
    result.unwrap();
    assert!(output.contains("Task REJECTED by Director"));
}
