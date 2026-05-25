use forge_core::pure::task_machine::{AgentRole, PulsePhase, TaskStatus};
use forge_core::registry::{self, Task, TaskPulse};
use forge_core::validator::SchemaValidator;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_schema_validator_lax_mode_integration() {
    let temp = tempdir().unwrap();
    let schema_dir = temp.path().join("forge/assets/schemas");
    fs::create_dir_all(&schema_dir).unwrap();

    // Write a strict schema (additionalProperties: false)
    let schema = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["id"],
        "properties": {
            "id": { "type": "string" }
        }
    });
    fs::write(schema_dir.join("task.json"), schema.to_string()).unwrap();

    let validator = SchemaValidator::new(&schema_dir);

    let data_with_unknown = json!({
        "id": "T01",
        "unknown_field": "should be ignored in lax mode"
    });

    // Strict validation should fail
    assert!(validator.validate("task", &data_with_unknown).is_err());

    // Lax validation should succeed
    validator
        .validate_lax("task", &data_with_unknown)
        .expect("Lax validation should succeed for task with unknown fields");
}

#[test]
fn test_task_machine_recovery_transitions_integration() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let global_id = "S0001-B001-T1";

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let task_path = tasks_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Stuck,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // Initialize pulse with STUCK status
    let pulse_dir = root.join("forge/.runtime/tasks").join(global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(registry::PulseContext {
            status: Some(TaskStatus::Stuck),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    // Governor recovery: STUCK -> IN_PROGRESS
    registry::transition_task(
        &task_path,
        TaskStatus::Stuck,
        TaskStatus::InProgress,
        Some(AgentRole::Governor),
        Some(global_id),
        None,
    )
    .expect("Governor should be able to recover STUCK task to IN_PROGRESS");

    assert_eq!(
        registry::get_task_status(&task_path, global_id),
        TaskStatus::InProgress
    );

    // Recovery: PROPOSED -> IN_PROGRESS
    let mut pulse = registry::TaskPulse::read(root, global_id).unwrap();
    let mut ctx = pulse.context.unwrap();
    ctx.status = Some(TaskStatus::Proposed);
    pulse.context = Some(ctx);
    pulse.write(root, global_id).unwrap();

    registry::transition_task(
        &task_path,
        TaskStatus::Proposed,
        TaskStatus::InProgress,
        Some(AgentRole::Governor),
        Some(global_id),
        None,
    )
    .expect("Governor should be able to transition PROPOSED task directly to IN_PROGRESS");

    assert_eq!(
        registry::get_task_status(&task_path, global_id),
        TaskStatus::InProgress
    );
}

#[test]
fn test_pulse_phase_orchestration_integration() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let global_id = "S0001-B001-T1";

    // 1. Setup initial pulse state (IDLE)
    let pulse_dir = root.join("forge/.runtime/tasks").join(global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(registry::PulseContext {
            phase: PulsePhase::Idle,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(root, global_id).unwrap();

    // 2. IDLE -> IMPLEMENTATION (Foreman only)
    registry::TaskPulse::transition_phase(
        root,
        global_id,
        PulsePhase::Idle,
        PulsePhase::Implementation,
        Some(AgentRole::Foreman),
    )
    .expect("Foreman starts implementation");

    // 3. IMPLEMENTATION -> INSPECTION_PENDING (Smith only)
    registry::TaskPulse::transition_phase(
        root,
        global_id,
        PulsePhase::Implementation,
        PulsePhase::InspectionPending,
        Some(AgentRole::Smith),
    )
    .expect("Smith completes implementation");

    // Verify rejection (e.g., Foreman cannot transition IMPLEMENTATION -> INSPECTION_PENDING)
    let res = registry::TaskPulse::transition_phase(
        root,
        global_id,
        PulsePhase::InspectionPending,
        PulsePhase::Inspection,
        Some(AgentRole::Smith), // Smith trying to start inspection (Foreman's job to move to Inspection phase)
    );
    assert!(
        res.is_err(),
        "Smith should not be able to transition to INSPECTION phase"
    );

    // 4. INSPECTION_PENDING -> INSPECTION (Foreman only)
    registry::TaskPulse::transition_phase(
        root,
        global_id,
        PulsePhase::InspectionPending,
        PulsePhase::Inspection,
        Some(AgentRole::Foreman),
    )
    .expect("Foreman starts inspection");

    let updated_pulse = registry::TaskPulse::read(root, global_id).unwrap();
    assert_eq!(updated_pulse.context.unwrap().phase, PulsePhase::Inspection);
}
