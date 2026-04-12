use crate::commands::work::orchestrator::{handle_interactive_pulse, run_with_writer};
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
                    status: TaskStatus::Proposed,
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
    let res = run_with_writer(path.clone(), false, false, 1, 1, &mut buffer).await;
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_handle_interactive_pulse_exhaustive() {
    let mut writer = Vec::new();
    let proposed = vec!["S1-B1-T1".to_string()];
    let review = vec!["S1-B1-T2".to_string()];
    let ready = vec!["S1-B1-T3".to_string()];

    // Case 1: Yes
    let mut reader = std::io::Cursor::new("y\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(res);

    // Case 2: No
    let mut reader = std::io::Cursor::new("n\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(!res);

    // Case 3: Empty (default Yes)
    let mut reader = std::io::Cursor::new("\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(res);

    // Case 4: force_yes
    let mut reader = std::io::Cursor::new("n\n");
    let res = handle_interactive_pulse(
        &mut writer,
        true,
        &proposed,
        &review,
        &ready,
        &mut reader,
        true,
    )
    .unwrap();
    assert!(res);

    // Case 5: not interactive
    let mut reader = std::io::Cursor::new("n\n");
    let res = handle_interactive_pulse(
        &mut writer,
        false,
        &proposed,
        &review,
        &ready,
        &mut reader,
        false,
    )
    .unwrap();
    assert!(res);
}
