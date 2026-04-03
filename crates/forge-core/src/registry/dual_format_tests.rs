use super::*;
use crate::pure::task_machine::{SpecificationStatus, TaskStatus};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_read_task_json_and_toon() {
    let temp = tempdir().unwrap();
    let json_path = temp.path().join("task.json");
    let toon_path = temp.path().join("task.toon");

    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Test Task".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };

    // 1. Write as JSON
    let json_content = serde_json::to_string_pretty(&task).unwrap();
    fs::write(&json_path, json_content).unwrap();

    // 2. Read as JSON
    let read_json = read_task(&json_path).unwrap();
    assert_eq!(read_json.id, "T01");

    // 3. Write as TOON
    let toon_content = toon_format::encode_default(&task).unwrap();
    fs::write(&toon_path, toon_content).unwrap();

    // 4. Read as TOON
    let read_toon = read_task(&toon_path).unwrap();
    assert_eq!(read_toon.id, "T01");
}

#[test]
fn test_write_prefers_toon_for_new_file() {
    let temp = tempdir().unwrap();
    // We pass a path without extension, it should write .toon if it's new
    let base_path = temp.path().join("new_task");
    let toon_path = temp.path().join("new_task.toon");

    let task = Task {
        id: "NEW".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };

    write_task(&base_path, &task).unwrap();

    assert!(toon_path.exists());
    assert!(!base_path.exists());

    let read_back = read_task(&toon_path).unwrap();
    assert_eq!(read_back.id, "NEW");
}

#[test]
fn test_read_manifest_with_specs_toon() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("manifest.toon");

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec_1".to_string(),
            status: Some(SpecificationStatus::Approved),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                ..Default::default()
            }],
        }],
        ..Default::default()
    };

    let toon_content = toon_format::encode_default(&manifest).unwrap();
    fs::write(&path, &toon_content).unwrap();

    let read_back = read_manifest(&path).unwrap();
    assert_eq!(read_back.specifications.len(), 1);
    assert_eq!(read_back.specifications[0].id, "S0001");
}

#[test]
fn test_write_prefers_existing_toon() {
    let temp = tempdir().unwrap();
    let json_path = temp.path().join("existing.json");
    let toon_path = temp.path().join("existing.toon");

    let task = Task {
        id: "E1".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };

    // Create existing TOON file
    let toon_content = toon_format::encode_default(&task).unwrap();
    fs::write(&toon_path, toon_content).unwrap();

    // Try to write to the .json path
    let mut updated = task.clone();
    updated.title = "Updated".to_string();
    write_task(&json_path, &updated).unwrap();

    assert!(toon_path.exists());
    assert!(!json_path.exists());

    let content = fs::read_to_string(&toon_path).unwrap();
    assert!(content.contains("title: Updated"));
}

#[test]
fn test_pulse_dual_format() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let task_id = "S0001-B001-T01";
    let pulse_dir = root.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();

    let pulse = TaskPulse::default();

    // 1. Write as TOON
    let toon_path = pulse_dir.join(format!("{}.toon", task_id));
    let toon_content = toon_format::encode_default(&pulse).unwrap();
    fs::write(&toon_path, toon_content).unwrap();

    // 2. Read as TOON
    let read_toon = TaskPulse::read(root, task_id).unwrap();
    assert_eq!(read_toon.context, pulse.context);

    // 3. Write back (should prefer existing TOON)
    read_toon.write(root, task_id).unwrap();
    assert!(toon_path.exists());
}
