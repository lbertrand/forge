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
    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Ready).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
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

    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Ready).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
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

    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::InProgress).unwrap());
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

    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Ready).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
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

    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Ready).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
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

#[test]
fn test_transition_task_review_paths() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    // IN_PROGRESS -> REVIEW (Foreman)
    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::InProgress).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::InProgress,
        TaskStatus::Review,
        Some(AgentRole::Foreman),
        Some(global_id),
    )
    .unwrap();

    // REVIEW -> PROPOSED (Chief)
    transition_task(
        &task_path,
        TaskStatus::Review,
        TaskStatus::Proposed,
        Some(AgentRole::Chief),
        Some(global_id),
    )
    .unwrap();
    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Proposed);

    // REVIEW -> READY (Chief Rework)
    let mut pulse = TaskPulse::read(temp.path(), global_id).unwrap();
    let mut ctx = pulse.context.unwrap();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Review).unwrap());
    pulse.context = Some(ctx);
    pulse.write(temp.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::Review,
        TaskStatus::Ready,
        Some(AgentRole::Chief),
        Some(global_id),
    )
    .unwrap();
    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Ready);
}

#[test]
fn test_transition_task_governor_escape_hatches() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    // PROPOSED -> STUCK
    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Proposed).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::Proposed,
        TaskStatus::Stuck,
        Some(AgentRole::Governor),
        Some(global_id),
    )
    .unwrap();
    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Stuck);

    // STUCK -> DEAD-LETTER
    transition_task(
        &task_path,
        TaskStatus::Stuck,
        TaskStatus::DeadLetter,
        Some(AgentRole::Governor),
        Some(global_id),
    )
    .unwrap();
    assert_eq!(
        get_task_status(&task_path, global_id),
        TaskStatus::DeadLetter
    );

    // DEAD-LETTER -> DEPRECATED
    transition_task(
        &task_path,
        TaskStatus::DeadLetter,
        TaskStatus::Deprecated,
        Some(AgentRole::Governor),
        Some(global_id),
    )
    .unwrap();
    assert_eq!(
        get_task_status(&task_path, global_id),
        TaskStatus::Deprecated
    );
}

#[test]
fn test_transition_task_pending_to_ready_dependency_enforcement() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let t1_path = tasks_dir.join("T1.json");
    let t2_path = tasks_dir.join("T2.json");

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    fs::write(&t1_path, serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(&t2_path, serde_json::to_string(&t2).unwrap()).unwrap();

    // Set T1 to InProgress via pulse
    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::InProgress).unwrap());
    let t1_pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    t1_pulse.write(root, "S0001-B001-T1").unwrap();

    // Attempt T2 PENDING -> READY
    let res = transition_task(
        &t2_path,
        TaskStatus::Pending,
        TaskStatus::Ready,
        Some(AgentRole::Governor),
        Some("S0001-B001-T2"),
    );

    assert!(
        res.is_err(),
        "PENDING -> READY should fail if dependency is not COMPLETED"
    );
    assert!(res.unwrap_err().to_string().contains("is not COMPLETED"));

    // Now set T1 to COMPLETED via pulse AND registry (authorized terminal state)
    let mut t1_pulse = TaskPulse::read(root, "S0001-B001-T1").unwrap();
    let mut ctx = t1_pulse.context.unwrap();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Completed).unwrap());
    t1_pulse.context = Some(ctx);
    t1_pulse.write(root, "S0001-B001-T1").unwrap();

    let mut t1_registry = t1;
    t1_registry.status = TaskStatus::Completed;
    fs::write(&t1_path, serde_json::to_string(&t1_registry).unwrap()).unwrap();

    // Retry T2 PENDING -> READY
    transition_task(
        &t2_path,
        TaskStatus::Pending,
        TaskStatus::Ready,
        Some(AgentRole::Governor),
        Some("S0001-B001-T2"),
    )
    .unwrap();

    assert_eq!(
        get_task_status(&t2_path, "S0001-B001-T2"),
        TaskStatus::Ready
    );
}

#[test]
fn test_transition_task_completed_is_terminal() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_test_env(&temp, global_id);

    let mut ctx = PulseContext::default();
    ctx.extra.insert("status".to_string(), serde_json::to_value(TaskStatus::Completed).unwrap());
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(temp.path(), global_id).unwrap();

    // COMPLETED -> READY (Should be illegal even for Governor)
    let res = transition_task(
        &task_path,
        TaskStatus::Completed,
        TaskStatus::Ready,
        Some(AgentRole::Governor),
        Some(global_id),
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "INVALID_TRANSITION");
}
