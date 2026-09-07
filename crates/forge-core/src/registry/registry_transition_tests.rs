use crate::pure::task_machine::{AgentRole, PulsePhase, TaskStatus};
use crate::registry::*;
use crate::sandbox::Sandbox;
use std::fs;
use tempfile::tempdir;

fn setup_sandbox_test_env(sandbox: &Sandbox, _global_id: &str) -> std::path::PathBuf {
    sandbox.init_git().unwrap();

    let tasks_dir = "forge/registry/specifications/S0001/blueprints/B001/tasks";
    sandbox.create_dir(tasks_dir).unwrap();
    let pulse_dir = "forge/_runtime/pulses";
    sandbox.create_dir(pulse_dir).unwrap();

    let task_path = format!("{tasks_dir}/T1.md");
    sandbox.write_file(&task_path, "# T1: Test Title").unwrap();

    sandbox.join(task_path).unwrap()
}

fn setup_tempdir_test_env(temp: &tempfile::TempDir, _global_id: &str) -> std::path::PathBuf {
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();
    let pulse_dir = root.join("forge/_runtime/tasks/").join(_global_id);
    std::fs::create_dir_all(&pulse_dir).unwrap();

    let task_path = tasks_dir.join("T1.md");
    std::fs::write(&task_path, "# T1: Test Title").unwrap();

    task_path
}

#[test]
fn test_transition_task_status_mismatch_detailed() {
    let temp = tempdir().unwrap();
    let global_id = "S0001-B001-T1";
    let task_path = setup_tempdir_test_env(&temp, global_id);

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
    let task_path = setup_tempdir_test_env(&temp, global_id);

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
    let task_path = setup_tempdir_test_env(&temp, global_id);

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
    let task_path = setup_tempdir_test_env(&temp, global_id);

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

#[test]
fn test_write_task_success() {
    let sandbox = Sandbox::new();
    let path = sandbox.join("T1.md").unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        ..Default::default()
    };

    // 1. Initial write
    write_task(&path, &t1, None).unwrap();

    let read_back = read_task(&path).unwrap();
    assert_eq!(read_back.id, "T1");
}

#[test]
fn test_write_task_referential_integrity() {
    let sandbox = Sandbox::new();
    let bp_dir = sandbox.join("spec/bp/tasks").unwrap();
    fs::create_dir_all(&bp_dir).unwrap();
    let path = bp_dir.join("T2.md");

    // 1. Self-reference in blocks
    let mut t2 = Task {
        id: "T2".to_string(),
        blocks: vec!["T2".to_string()],
        ..Default::default()
    };
    let res = write_task(&path, &t2, None);
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "SELF_REFERENCE");

    // 2. Duplicate dependency
    t2.blocks = vec![];
    t2.depends_on = vec!["T1".to_string(), "T1".to_string()];
    let res = write_task(&path, &t2, None);
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "DUPLICATE_DEPENDENCY");

    // 3. Dangling reference
    t2.depends_on = vec!["T1".to_string()];
    let res = write_task(&path, &t2, None);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("DANGLING_REFERENCE"));

    // 4. Success case
    sandbox.write_file("spec/bp/tasks/T1.md", "").unwrap();
    write_task(&path, &t2, None).unwrap();
}

#[test]
fn test_transition_task_success() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initialize pulse with READY status
    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    // READY -> IN_PROGRESS (Foreman only)
    transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    )
    .unwrap();

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::InProgress);
}

#[test]
fn test_transition_task_invalid_transition() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    // READY -> COMPLETED (Not a valid transition in TaskMachine)
    let res = transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::Completed,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "INVALID_TRANSITION");

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::Ready);
}

#[test]
fn test_transition_task_status_mismatch() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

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
    assert!(res.unwrap_err().to_string().contains("STATUS_MISMATCH"));

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::InProgress);
}

#[test]
fn test_transition_task_role_enforcement() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    // READY -> IN_PROGRESS (Foreman only, Smith attempt)
    let res = transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Smith),
        Some(global_id),
        None,
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "INVALID_TRANSITION");

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::Ready);
}

#[test]
fn test_transition_task_atomic_locking() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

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
                None,
            )
        }));
    }

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

    let success_count = results.iter().filter(|r| r.is_ok()).count();
    let mismatch_count = results
        .iter()
        .filter(|r| {
            r.is_err()
                && r.as_ref()
                    .unwrap_err()
                    .to_string()
                    .contains("STATUS_MISMATCH")
        })
        .count();

    assert_eq!(success_count, 1);
    assert_eq!(mismatch_count, 9);

    let status = get_task_status(&task_path, global_id);
    assert_eq!(status, TaskStatus::InProgress);
}

#[test]
fn test_transition_task_review_paths() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // IN_PROGRESS -> REVIEW (Foreman)
    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        phase: PulsePhase::ReviewPending,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::InProgress,
        TaskStatus::Review,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    )
    .unwrap();

    // REVIEW -> PROPOSED (Chief)
    let mut pulse = TaskPulse::read(&sandbox.path(), global_id).unwrap();
    let mut ctx = pulse.context.unwrap();
    ctx.phase = PulsePhase::Review;
    pulse.context = Some(ctx);
    pulse.write(&sandbox.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::Review,
        TaskStatus::Proposed,
        Some(AgentRole::Chief),
        Some(global_id),
        None,
    )
    .unwrap();
    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Proposed);

    // PROPOSED -> APPROVED (Governor)
    transition_task(
        &task_path,
        TaskStatus::Proposed,
        TaskStatus::Approved,
        Some(AgentRole::Governor),
        Some(global_id),
        None,
    )
    .unwrap();
    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Approved);

    // REVIEW -> READY (Chief Rework)
    let mut pulse = TaskPulse::read(&sandbox.path(), global_id).unwrap();
    let mut ctx = pulse.context.unwrap();
    ctx.status = Some(TaskStatus::Review);
    pulse.context = Some(ctx);
    pulse.write(&sandbox.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::Review,
        TaskStatus::Ready,
        Some(AgentRole::Chief),
        Some(global_id),
        None,
    )
    .unwrap();
    assert_eq!(get_task_status(&task_path, global_id), TaskStatus::Ready);
}

#[test]
fn test_transition_task_governor_escape_hatches() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // PROPOSED -> STUCK
    let ctx = PulseContext {
        status: Some(TaskStatus::Proposed),
        ..Default::default()
    };

    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    transition_task(
        &task_path,
        TaskStatus::Proposed,
        TaskStatus::Stuck,
        Some(AgentRole::Governor),
        Some(global_id),
        None,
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
        None,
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
        None,
    )
    .unwrap();
    assert_eq!(
        get_task_status(&task_path, global_id),
        TaskStatus::Deprecated
    );
}

#[test]
fn test_transition_task_pending_to_ready_dependency_enforcement() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let t1_path = tasks_dir.join("T1.md");
    let t2_path = tasks_dir.join("T2.md");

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

    let manifest_path = root.join("forge/registry/manifest.json");
    let manifest = crate::registry::manifest::Manifest {
        specifications: vec![crate::registry::manifest::SpecificationEntry {
            id: "S0001".to_string(),
            blueprints: vec![crate::registry::manifest::BlueprintEntry {
                id: "B001".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    crate::registry::manifest::write_manifest(&manifest_path, &manifest).unwrap();

    write_task(&t1_path, &t1, Some("S0001-B001-T1")).unwrap();
    write_task(&t2_path, &t2, Some("S0001-B001-T2")).unwrap();

    // Set T1 to InProgress via pulse
    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    let t1_pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    t1_pulse.write(&root, "S0001-B001-T1").unwrap();

    // Attempt T2 PROPOSED -> READY
    let res = transition_task(
        &t2_path,
        TaskStatus::Proposed,
        TaskStatus::Ready,
        Some(AgentRole::Governor),
        Some("S0001-B001-T2"),
        None,
    );

    assert!(
        res.is_err(),
        "PROPOSED -> READY should fail if dependency is not COMPLETED"
    );
    assert!(res.unwrap_err().to_string().contains("is not COMPLETED"));

    // Now set T1 to COMPLETED via pulse AND registry (authorized terminal state)
    let mut t1_pulse = TaskPulse::read(&root, "S0001-B001-T1").unwrap();
    let mut ctx = t1_pulse.context.take().unwrap();
    ctx.status = Some(TaskStatus::Completed);
    t1_pulse.context = Some(ctx);
    t1_pulse.write(&root, "S0001-B001-T1").unwrap();

    // Retry T2 PROPOSED -> READY
    transition_task(
        &t2_path,
        TaskStatus::Proposed,
        TaskStatus::Ready,
        Some(AgentRole::Governor),
        Some("S0001-B001-T2"),
        None,
    )
    .unwrap();

    assert_eq!(
        get_task_status(&t2_path, "S0001-B001-T2"),
        TaskStatus::Ready
    );
}

#[test]
fn test_transition_task_completed_is_terminal() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    let ctx = PulseContext {
        status: Some(TaskStatus::Completed),
        ..Default::default()
    };

    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    // COMPLETED -> READY (Should be illegal even for Governor)
    let res = transition_task(
        &task_path,
        TaskStatus::Completed,
        TaskStatus::Ready,
        Some(AgentRole::Governor),
        Some(global_id),
        None,
    );

    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "INVALID_TRANSITION");
}

#[test]
fn test_transition_task_stuck_to_ready_reset() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initialize pulse with STUCK status and failure count
    let ctx = PulseContext {
        status: Some(TaskStatus::Stuck),
        failure_count: 3,
        rework_count: 0,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    // STUCK -> READY (Planner)
    transition_task(
        &task_path,
        TaskStatus::Stuck,
        TaskStatus::Ready,
        Some(AgentRole::Planner),
        Some(global_id),
        None,
    )
    .unwrap();

    // Verify reset and increment
    let updated_pulse = TaskPulse::read(&sandbox.path(), global_id).unwrap();
    let updated_ctx = updated_pulse.context.unwrap();
    assert_eq!(updated_ctx.status, Some(TaskStatus::Ready));
    assert_eq!(updated_ctx.failure_count, 0);
    assert_eq!(updated_ctx.rework_count, 1);
}

#[test]
fn test_transition_task_dead_letter_resurrection() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initialize pulse with DEAD-LETTER status and high rework count
    let ctx = PulseContext {
        status: Some(TaskStatus::DeadLetter),
        phase: PulsePhase::Review,
        failure_count: 5,
        rework_count: 5,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(ctx),
        ..Default::default()
    };
    pulse.write(&sandbox.path(), global_id).unwrap();

    // DEAD-LETTER -> PROPOSED (Governor resurrection)
    transition_task(
        &task_path,
        TaskStatus::DeadLetter,
        TaskStatus::Proposed,
        Some(AgentRole::Governor),
        Some(global_id),
        None,
    )
    .unwrap();

    // Verify full reset
    let updated_pulse = TaskPulse::read(&sandbox.path(), global_id).unwrap();
    let updated_ctx = updated_pulse.context.unwrap();
    assert_eq!(updated_ctx.status, Some(TaskStatus::Proposed));
    assert_eq!(updated_ctx.failure_count, 0);
    assert_eq!(updated_ctx.rework_count, 0);
}

#[test]
fn test_transition_task_atomic_phase_success() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initial state: READY / IDLE
    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        phase: PulsePhase::Idle,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

    // Atomic: READY -> IN_PROGRESS AND IDLE -> IMPLEMENTATION
    transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Foreman),
        Some(global_id),
        Some(PulsePhase::Implementation),
    )
    .unwrap();

    let updated = TaskPulse::read(&sandbox.path(), global_id)
        .unwrap()
        .context
        .unwrap();
    assert_eq!(updated.status, Some(TaskStatus::InProgress));
    assert_eq!(updated.phase, PulsePhase::Implementation);
}

#[test]
fn test_transition_task_auto_sync_idle_to_implementation() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initial state: READY / IDLE
    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        phase: PulsePhase::Idle,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

    // When to_phase is None, transition_task should auto-sync IDLE -> IMPLEMENTATION
    transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(AgentRole::Foreman),
        Some(global_id),
        None,
    )
    .unwrap();

    let updated = TaskPulse::read(&sandbox.path(), global_id)
        .unwrap()
        .context
        .unwrap();
    assert_eq!(updated.status, Some(TaskStatus::InProgress));
    assert_eq!(updated.phase, PulsePhase::Implementation);
}

#[test]
fn test_transition_task_atomic_phase_violation() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initial state: IN_PROGRESS / IMPLEMENTATION
    // Note: Transition to REVIEW status requires AUDIT or REVIEW_PENDING phase.
    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        phase: PulsePhase::Implementation,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

    // Try to go to REVIEW status. Even if we try to change phase to REVIEW atomically,
    // the INVALID_PHASE_TRANSITION check triggers first because it validates the phase movement.
    let res = transition_task(
        &task_path,
        TaskStatus::InProgress,
        TaskStatus::Review,
        Some(AgentRole::Foreman),
        Some(global_id),
        Some(PulsePhase::Review),
    );

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("INVALID_PHASE_TRANSITION"),
        "Expected INVALID_PHASE_TRANSITION, got: {err_msg}"
    );

    // Verify no side effects (atomic)
    let updated = TaskPulse::read(&sandbox.path(), global_id)
        .unwrap()
        .context
        .unwrap();
    assert_eq!(updated.status, Some(TaskStatus::InProgress));
    assert_eq!(updated.phase, PulsePhase::Implementation);
}

#[test]
fn test_transition_task_status_phase_violation_only() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initial state: IN_PROGRESS / AUDIT_PENDING
    // Note: Transition to REVIEW status requires AUDIT or REVIEW_PENDING phase.
    // AUDIT_PENDING is a legal preceding phase for AUDIT, but not for REVIEW status.
    let ctx = PulseContext {
        status: Some(TaskStatus::InProgress),
        phase: PulsePhase::AuditPending,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

    // Foreman can transition AUDIT_PENDING -> AUDIT (Phase transition is legal)
    // But transition to REVIEW status is NOT legal from AUDIT_PENDING phase.
    let res = transition_task(
        &task_path,
        TaskStatus::InProgress,
        TaskStatus::Review,
        Some(AgentRole::Foreman),
        Some(global_id),
        Some(PulsePhase::Audit),
    );

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("PHASE_VIOLATION"),
        "Expected PHASE_VIOLATION, got: {err_msg}"
    );

    // Verify no side effects (atomic)
    let updated = TaskPulse::read(&sandbox.path(), global_id)
        .unwrap()
        .context
        .unwrap();
    assert_eq!(updated.status, Some(TaskStatus::InProgress));
    assert_eq!(updated.phase, PulsePhase::AuditPending);
}

#[test]
fn test_transition_task_ready_to_in_progress_phase_violation() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let task_path = setup_sandbox_test_env(&sandbox, global_id);

    // Initial state: READY, but invalid phase (INSPECTION)
    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        phase: PulsePhase::Inspection,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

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
    assert!(
        err_msg.contains("PHASE_VIOLATION"),
        "Expected PHASE_VIOLATION, got: {err_msg}"
    );
}

#[test]
fn test_transition_pulse_phase_status_conflict() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let _task_path = setup_sandbox_test_env(&sandbox, global_id);

    // State: READY / IDLE
    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        phase: PulsePhase::Idle,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

    // Foreman tries to transition IDLE -> IMPLEMENTATION directly without transitioning task status to IN_PROGRESS
    // IMPLEMENTATION is not permitted while status is READY!
    let res = TaskPulse::transition_phase(
        &sandbox.path(),
        global_id,
        PulsePhase::Idle,
        PulsePhase::Implementation,
        Some(AgentRole::Foreman),
    );

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("STATUS_PHASE_CONFLICT"),
        "Expected STATUS_PHASE_CONFLICT, got: {err_msg}"
    );
}

#[test]
fn test_transition_pulse_phase_governor_bypass() {
    let sandbox = Sandbox::new();
    let global_id = "S0001-B001-T1";
    let _task_path = setup_sandbox_test_env(&sandbox, global_id);

    // State: READY / IDLE
    let ctx = PulseContext {
        status: Some(TaskStatus::Ready),
        phase: PulsePhase::Idle,
        ..Default::default()
    };
    TaskPulse {
        context: Some(ctx),
        ..Default::default()
    }
    .write(&sandbox.path(), global_id)
    .unwrap();

    // Governor bypasses STATUS_PHASE_CONFLICT for emergency reconciliation
    let res = TaskPulse::transition_phase(
        &sandbox.path(),
        global_id,
        PulsePhase::Idle,
        PulsePhase::Implementation,
        Some(AgentRole::Governor),
    );

    assert!(res.is_ok());
    let updated = TaskPulse::read(&sandbox.path(), global_id)
        .unwrap()
        .context
        .unwrap();
    assert_eq!(updated.phase, PulsePhase::Implementation);
}

mod when_reporting_why_a_transition_was_refused {
    use super::*;
    use crate::registry::TransitionError;

    /// The state machine's refusal is matchable by variant, and its message is
    /// unchanged from when it was a bare `anyhow!("INVALID_TRANSITION")`.
    #[test]
    fn should_expose_a_disallowed_transition_as_a_typed_error() {
        let sandbox = Sandbox::new();
        let global_id = "S0001-B001-T1";
        let task_path = setup_sandbox_test_env(&sandbox, global_id);

        let pulse = TaskPulse {
            context: Some(PulseContext {
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&sandbox.path(), global_id).unwrap();

        let err = transition_task(
            &task_path,
            TaskStatus::Ready,
            TaskStatus::Completed,
            Some(AgentRole::Foreman),
            Some(global_id),
            None,
        )
        .expect_err("Ready -> Completed is not a legal pair");

        assert!(matches!(
            err.downcast_ref::<TransitionError>(),
            Some(TransitionError::NotAllowed)
        ));
        assert_eq!(err.to_string(), "INVALID_TRANSITION");
    }

    /// RE-56: a dirty worktree is reported as its own variant, which is what
    /// worker::review downcasts on to escalate the task to STUCK.
    #[test]
    fn should_expose_a_dirty_worktree_as_a_hygiene_violation() {
        let sandbox = Sandbox::new();
        let global_id = "S0001-B001-T1";
        let task_path = setup_sandbox_test_env(&sandbox, global_id);

        let pulse = TaskPulse {
            context: Some(PulseContext {
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&sandbox.path(), global_id).unwrap();

        // A worktree for this task that is a git repo and has an uncommitted file.
        let workspace = sandbox
            .join(format!("forge/_runtime/workspaces/{global_id}"))
            .unwrap();
        fs::create_dir_all(&workspace).unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&workspace)
            .arg("init")
            .output()
            .unwrap();
        fs::write(workspace.join("dirty.txt"), "uncommitted").unwrap();

        let err = transition_task(
            &task_path,
            TaskStatus::Review,
            TaskStatus::Proposed,
            Some(AgentRole::Chief),
            Some(global_id),
            None,
        )
        .expect_err("proposing from a dirty worktree must be refused");

        match err.downcast_ref::<TransitionError>() {
            Some(TransitionError::HygieneViolation { global_id: gid }) => {
                assert_eq!(gid, global_id);
            }
            other => panic!("expected a HygieneViolation, got {other:?}"),
        }
    }
}
