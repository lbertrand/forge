use crate::commands::work::orchestrator::run_with_writer;
use crate::commands::work::tests::setup_test_agents;
use forge_core::pure::task_machine::{PulsePhase, TaskStatus};
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, Task};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_proposed_task_loop() {
    let _guard = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_agents(&path);

    let manifest = Manifest {
        project: "Test".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                tasks: vec![forge_core::registry::manifest::TaskEntry {
                    id: "T1".to_string(),
                    title: "T1".to_string(),
                    status: TaskStatus::Proposed,
                    computed_status: TaskStatus::Proposed,
                    computed_phase: PulsePhase::Proposed,
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let bp_dir = reg_dir.join("specifications/S1/blueprints/B1");
    fs::create_dir_all(bp_dir.join("tasks")).unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B1").unwrap();

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    fs::write(
        bp_dir.join("tasks/T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let res = run_with_writer(path.clone(), &mut buffer, 1, 1, false, false, shutdown_rx).await;
    assert!(res.is_ok());
}
