use crate::commands::work::orchestrator::run_with_writer;
use crate::commands::work::tests::setup_test_agents;
use forge_core::pure::task_machine::{BlueprintStatus, SpecificationStatus};
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, Task, TaskStatus};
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
            status: Some(SpecificationStatus::Approved),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
                tasks: vec![forge_core::registry::manifest::TaskEntry {
                    id: "T1".to_string(),
                    title: "T1".to_string(),
                    status: TaskStatus::Proposed, // Will be overridden by actual file status in some places but good to have
                }],
            }],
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
    // Non-continuous, non-interactive. Should process proposed task and exit.
    let res = run_with_writer(path.clone(), false, false, 1, 1, &mut buffer).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_orchestrator_dead_letter_detection() {
    let _guard = forge_core::test_utils::SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_agents(&path);

    let manifest = Manifest {
        project: "Test".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            status: Some(SpecificationStatus::Approved),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
                tasks: vec![forge_core::registry::manifest::TaskEntry {
                    id: "T1".to_string(),
                    title: "T1".to_string(),
                    status: TaskStatus::Proposed, // Will be overridden by actual file status in some places but good to have
                }],
            }],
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
        status: TaskStatus::DeadLetter,
        ..Default::default()
    };
    fs::write(
        bp_dir.join("tasks/T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let res = run_with_writer(path.clone(), false, false, 1, 1, &mut buffer).await;
    assert!(res.is_ok());
    assert!(String::from_utf8_lossy(&buffer).contains("Logical impossibility detected"));
}
