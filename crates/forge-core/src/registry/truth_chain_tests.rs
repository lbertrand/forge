use crate::pure::task_machine::TaskStatus;
use crate::registry::manifest::Manifest;
use crate::registry::pulse::{PulseContext, TaskPulse};
use crate::registry::task::{get_task_status, transition_task};
use crate::registry::utils::read_registry;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_truth_chain_pulse_over_manifest_terminal() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let task_path = tasks_dir.join("T01.json");
    fs::write(&task_path, "{}").unwrap();

    // 1. Manifest says COMPLETED
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "COMPLETED" }]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // 2. Pulse says IN_PROGRESS (e.g. some manual intervention or testing)
    let pulse_dir = root.join("forge/.runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    // 3. get_task_status SHOULD return IN_PROGRESS because Pulse > Manifest
    // CURRENTLY it returns COMPLETED because Manifest terminal status wins.
    let status = get_task_status(&task_path, "S0001-B001-T01");
    assert_eq!(
        status,
        TaskStatus::InProgress,
        "Pulse status should win over Manifest COMPLETED"
    );
}

#[test]
fn test_transition_task_multi_write_to_manifest() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let task_path = tasks_dir.join("T01.json");

    let task = crate::registry::task::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": task.title,
        "status": "READY"
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "READY" }]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // Transition READY -> IN_PROGRESS
    transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(crate::pure::task_machine::AgentRole::Foreman),
        Some("S0001-B001-T01"),
        None,
    )
    .unwrap();

    // Verify manifest was updated
    let manifest: Manifest = read_registry(&manifest_path).unwrap();
    let task_entry = &manifest.specifications[0].blueprints[0].tasks[0];
    assert_eq!(
        task_entry.status,
        TaskStatus::InProgress,
        "transition_task should update manifest.json"
    );
}

#[test]
fn test_manifest_removes_derived_status_from_disk() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    // Create manifest JSON with "status" fields for spec and blueprint (which should be removed)
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "status": "APPROVED",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "status": "READY",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "COMPLETED" }]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // Call read_manifest (it populates computed_status)
    let manifest = crate::registry::manifest::read_manifest(&manifest_path).unwrap();
    assert_eq!(
        manifest.specifications[0].computed_status,
        crate::pure::task_machine::SpecificationStatus::Verified
    );

    // Call write_manifest (it should NOT write status for spec/blueprint)
    crate::registry::manifest::write_manifest(&manifest_path, &manifest).unwrap();

    // Read back as raw JSON to verify fields are gone
    let raw_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    let spec = &raw_json["specifications"][0];
    assert!(
        spec.get("status").is_none(),
        "Specification status should be removed from disk"
    );
    let bp = &spec["blueprints"][0];
    assert!(
        bp.get("status").is_none(),
        "Blueprint status should be removed from disk"
    );

    // Task status SHOULD remain
    assert_eq!(bp["tasks"][0]["status"], "COMPLETED");
}
