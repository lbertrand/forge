use super::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus};
use std::fs;
use std::io::Write;
use tempfile::{NamedTempFile, tempdir};

#[test]
fn test_task_pulse_context_failure_count() {
    let pulse = TaskPulse {
        context: Some(PulseContext {
            failure_count: 3,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(pulse.context.unwrap().failure_count, 3);
}

#[test]
fn test_blueprint_serialization() {
    let blueprint = Blueprint {
        id: "B001".to_string(),
        title: "Test Blueprint".to_string(),
        tasks: vec!["T01".to_string()],
    };

    let content = serde_json::to_string(&blueprint).unwrap();
    assert!(content.contains("\"id\""));
    // tasks is skip_serializing in Blueprint
    assert!(!content.contains("\"tasks\""));
}

#[test]
fn test_dynamic_task_discovery() {
    let temp_dir = tempfile::tempdir().unwrap();
    let project_root = temp_dir.path().to_path_buf();
    let bp_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();

    std::fs::write(tasks_dir.join("T01.json"), "{}").unwrap();
    std::fs::write(tasks_dir.join("T02.json"), "{}").unwrap();
    std::fs::write(tasks_dir.join("not-a-task.txt"), "{}").unwrap();

    let blueprint = get_blueprint_data(&project_root, "S0001", "B001").unwrap();

    assert!(blueprint.tasks.contains(&"T01".to_string()));
    assert!(blueprint.tasks.contains(&"T02".to_string()));
    assert_eq!(blueprint.tasks.len(), 2);
}

#[test]
fn test_read_manifest_success() {
    let mut file = NamedTempFile::new().unwrap();
    let content = r#"{
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "Test Spec",
                "blueprints": [
                    { "id": "B001", "title": "Foundation" }
                ]
            }
        ]
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let manifest = read_manifest(file.path()).unwrap();
    assert_eq!(manifest.project, "Forge");
    assert_eq!(manifest.specifications.len(), 1);
    assert_eq!(manifest.specifications[0].id, "S0001");
    assert_eq!(manifest.specifications[0].blueprints[0].id, "B001");
}

#[test]
fn test_read_task_success() {
    let mut file = NamedTempFile::new().unwrap();
    let content = r#"{
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "Test Task",
        "status": "PENDING",
        "depends_on": [],
        "blocks": ["T02"],
        "ears_requirements": ["The system shall work."]
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let task = read_task(file.path()).unwrap();
    assert_eq!(task.id, "T01");
    assert_eq!(task.blueprint, "B001");
    assert_eq!(task.specification, "S0001");
    assert_eq!(task.status, TaskStatus::Pending);
    assert_eq!(task.blocks, vec!["T02"]);
}

#[test]
fn test_status_display() {
    // TaskStatus
    assert_eq!(TaskStatus::Pending.to_string(), "PENDING");
    assert_eq!(TaskStatus::Ready.to_string(), "READY");
    assert_eq!(TaskStatus::InProgress.to_string(), "IN_PROGRESS");
    assert_eq!(TaskStatus::Review.to_string(), "REVIEW");
    assert_eq!(TaskStatus::Completed.to_string(), "COMPLETED");
    assert_eq!(TaskStatus::Stuck.to_string(), "STUCK");
    assert_eq!(TaskStatus::Deprecated.to_string(), "DEPRECATED");
    assert_eq!(TaskStatus::DeadLetter.to_string(), "DEAD-LETTER");

    // BlueprintStatus
    assert_eq!(BlueprintStatus::Draft.to_string(), "DRAFT");
    assert_eq!(BlueprintStatus::Proposed.to_string(), "PROPOSED");
    assert_eq!(BlueprintStatus::Approved.to_string(), "APPROVED");
    assert_eq!(
        BlueprintStatus::Implementation.to_string(),
        "IMPLEMENTATION"
    );
    assert_eq!(BlueprintStatus::Verified.to_string(), "VERIFIED");
    assert_eq!(BlueprintStatus::Deprecated.to_string(), "DEPRECATED");

    // ProjectPhase
    assert_eq!(ProjectPhase::Vision.to_string(), "VISION");
    assert_eq!(ProjectPhase::Planning.to_string(), "PLANNING");
    assert_eq!(ProjectPhase::Implementation.to_string(), "IMPLEMENTATION");
    assert_eq!(ProjectPhase::Review.to_string(), "REVIEW");
    assert_eq!(ProjectPhase::Stabilization.to_string(), "STABILIZATION");
    assert_eq!(ProjectPhase::Idle.to_string(), "IDLE");
}

#[test]
fn test_task_pulse_io() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let task_id = "S0001-B001-T01";

    // 1. Read missing (should return default)
    let pulse = TaskPulse::read(project_root, task_id).unwrap();
    assert_eq!(pulse, TaskPulse::default());

    // 2. Write and Read
    let mut pulse = TaskPulse::default();
    pulse.memory.push(Lesson {
        agent: "smith".to_string(),
        timestamp_secs: 100,
        insight: "test".to_string(),
        category: "technical".to_string(),
    });
    pulse.write(project_root, task_id).unwrap();

    let read_back = TaskPulse::read(project_root, task_id).unwrap();
    assert_eq!(pulse, read_back);

    // 3. Delete
    TaskPulse::delete(project_root, task_id).unwrap();
    let after_delete = TaskPulse::read(project_root, task_id).unwrap();
    assert_eq!(after_delete, TaskPulse::default());
}

#[test]
fn test_toon_serialization_roundtrip() {
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "Test Task".to_string(),
        status: TaskStatus::Ready,
        depends_on: vec![],
        blocks: vec!["T02".to_string()],
        ears_requirements: vec!["The system shall work.".to_string()],
        bdd_scenarios: vec![],
        ..Default::default()
    };

    let encoded = toon_format::encode_default(&task).unwrap();
    let decoded: Task = toon_format::decode_default(&encoded).unwrap();
    assert_eq!(task, decoded);
}

#[test]
fn test_blueprint_compute_status_task_read_fail() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let bp_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    // Invalid JSON task
    fs::write(tasks_dir.join("T01.json"), "INVALID").unwrap();

    let bp_entry = BlueprintEntry {
        id: "B001".to_string(),
        ..Default::default()
    };

    // Current logic: if directory exists but no valid tasks found, returns Draft (or manual status)
    // If a task is found but fails to read, it's skipped.
    let status = bp_entry.compute_status();
    assert_eq!(status, BlueprintStatus::Draft);
}

#[test]
fn test_blueprint_compute_status_from_explicit_field() {
    let b = BlueprintEntry {
        status: Some(BlueprintStatus::Draft),
        ..Default::default()
    };
    assert_eq!(b.compute_status(), BlueprintStatus::Draft);

    let b2 = BlueprintEntry {
        status: Some(BlueprintStatus::Proposed),
        ..Default::default()
    };
    assert_eq!(b2.compute_status(), BlueprintStatus::Proposed);
}
