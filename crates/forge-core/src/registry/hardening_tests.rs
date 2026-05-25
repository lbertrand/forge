use super::*;
use crate::pure::task_machine::{AgentRole, PulsePhase, TaskStatus};
use crate::registry::pulse::{PulseContext, TaskPulse};
use crate::registry::task::get_task_status;
use std::fs;
use tempfile::tempdir;

fn setup_test_env(temp: &tempfile::TempDir, _global_id: &str) -> std::path::PathBuf {
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let pulse_dir = root.join("forge/.runtime/tasks/").join(_global_id);
    fs::create_dir_all(&pulse_dir).unwrap();

    let task_path = tasks_dir.join("T1.md");
    fs::write(&task_path, "# T1: Test Title").unwrap();

    task_path
}

#[test]
fn test_transition_task_status_mismatch_detailed() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    // Attempt READY -> IN_PROGRESS but current is IN_PROGRESS
    let res = transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    );

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("STATUS_MISMATCH"));
    assert!(err_msg.contains("Current status is IN_PROGRESS"));
    assert!(err_msg.contains("expected READY"));
}

#[test]
fn test_transition_task_phase_violation_review() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    // IN_PROGRESS with phase IMPLEMENTATION (Bypassing Audit)
    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        phase: PulsePhase::Implementation,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    // Attempt transition to REVIEW
    let res = transition_task(
        &task_path,
        TaskStatus::InProgress,
        TaskStatus::Review,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    );

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("PHASE_VIOLATION"));
    assert!(err_msg.contains("requires pulse phase REVIEW_PENDING or REVIEW"));
}

#[test]
fn test_transition_task_phase_success_review() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    // IN_PROGRESS with phase REVIEW_PENDING (Ready for Review)
    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        phase: PulsePhase::ReviewPending,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    // Attempt transition to REVIEW
    transition_task(
        &task_path,
        TaskStatus::InProgress,
        TaskStatus::Review,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    )
    .unwrap();

    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Review);
}

#[test]
fn test_transition_task_phase_violation_proposed() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    // REVIEW with phase AUDIT (Bypassing Chief Review)
    let ctx = PulseContext {
        status: Some(TaskStatus::Review),
        phase: PulsePhase::Audit,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    // Attempt transition to PROPOSED
    let res = transition_task(
        &task_path,
        TaskStatus::Review,
        TaskStatus::Proposed,
        Some(AgentRole::Chief),
        Some(global_id),
        None,
    );

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("PHASE_VIOLATION"));
    assert!(err_msg.contains("requires pulse phase REVIEW"));
}
