use super::*;
use crate::pure::task_machine::{AgentRole, TaskStatus};
use crate::registry::pulse::{PulseContext, TaskPulse};
use crate::registry::task::{Task, get_task_status};
use std::fs;
use tempfile::tempdir;

fn setup_test_env(temp: &tempfile::TempDir, _global_id: &str) -> std::path::PathBuf {
    let root = temp.path();
    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let pulse_dir = root.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();

    let task_path = tasks_dir.join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    task_path
}

#[test]
fn test_transition_task_success() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    // Initialize pulse with READY status
    let mut pulse = TaskPulse::default();
    pulse.context = Some(PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    });
    pulse.write(temp.path(), global_id).unwrap();

    // READY -> IN_PROGRESS (Foreman only)
    transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Foreman),
        Some(global_id),
    )
    .unwrap();

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::InProgress);
}

#[test]
fn test_transition_task_invalid_transition() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    let mut pulse = TaskPulse::default();
    pulse.context = Some(PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    });
    pulse.write(temp.path(), global_id).unwrap();

    // READY -> COMPLETED (Not a valid transition in TaskMachine)
    let res = transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::Completed,
        Some(AgentRole::Foreman),
        Some(global_id),
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "INVALID_TRANSITION");

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::Ready);
}

#[test]
fn test_transition_task_status_mismatch() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    let mut pulse = TaskPulse::default();
    pulse.context = Some(PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    });
    pulse.write(temp.path(), global_id).unwrap();

    // Attempt READY -> IN_PROGRESS but current is IN_PROGRESS
    let res = transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Foreman),
        Some(global_id),
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "STATUS_MISMATCH");

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::InProgress);
}

#[test]
fn test_transition_task_role_enforcement() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    let mut pulse = TaskPulse::default();
    pulse.context = Some(PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    });
    pulse.write(temp.path(), global_id).unwrap();

    // READY -> IN_PROGRESS (Foreman only, Smith attempt)
    let res = transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Smith),
        Some(global_id),
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "INVALID_TRANSITION");

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::Ready);
}

#[test]
fn test_transition_task_atomic_locking() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    let mut pulse = TaskPulse::default();
    pulse.context = Some(PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    });
    pulse.write(temp.path(), global_id).unwrap();

    // Spawn multiple threads trying to transition
    let mut handles = vec![];
    for _ in 0..10 {
        let p = task_path.clone();
        let gid = global_id.to_string();
        handles.push(std::thread::spawn(move || {
            transition_task(
                &p,
                TaskStatus::Ready,
                TaskStatus::InProgress,
                Some(AgentRole::Foreman),
                Some(&gid),
            )
        }));
    }

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

    let success_count = results.iter().filter(|r| r.is_ok()).count();
    let mismatch_count = results
        .iter()
        .filter(|r| r.is_err() && r.as_ref().unwrap_err().to_string() == "STATUS_MISMATCH")
        .count();

    assert_eq!(success_count, 1);
    assert_eq!(mismatch_count, 9);

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::InProgress);
}
