use crate::pure::task_machine::{PulsePhase, TaskStatus};
use crate::registry::*;
use crate::sandbox::Sandbox;
use crate::transaction::AtomicTransaction;
use std::sync::{Arc, Barrier};
use std::thread;
use tempfile::{NamedTempFile, tempdir};

#[test]
fn test_task_pulse_patch_exhaustive_dedup_removed() {
    // This test was removed because the fields (checkpoints, memory, findings)
    // were removed from TaskPulse struct during schema refactor.
}

#[test]
fn test_task_pulse_delete_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let global_id = "S1-B1-T1";
    let pulse_dir = root.join("forge/_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let path = pulse_dir.join("pulse.json");
    std::fs::write(&path, "{}").unwrap();

    assert!(path.exists());
    TaskPulse::delete(root, global_id).unwrap();
    assert!(!path.exists());
}

#[test]
fn test_registry_stress_concurrency() {
    let file = NamedTempFile::new().unwrap();
    let manifest = Manifest {
        project: "StressTest".to_string(),
        version: "0.1.0".to_string(),
        ..Default::default()
    };
    write_manifest(file.path(), &manifest).unwrap();

    let num_threads = 20;
    let iterations = 50;
    let barrier = Arc::new(Barrier::new(num_threads));
    let path = file.path().to_path_buf();

    let mut handles = vec![];
    for i in 0..num_threads {
        let b = barrier.clone();
        let p = path.clone();
        handles.push(thread::spawn(move || {
            b.wait();
            for j in 0..iterations {
                let tx = AtomicTransaction::new(&p);
                tx.execute(|m: &mut Manifest| {
                    m.version = format!("{}-{}", i, j);
                    Ok(())
                })
                .unwrap();
            }
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let final_manifest = read_manifest(file.path(), None).unwrap();
    assert!(final_manifest.project == "StressTest");
}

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
fn test_task_pulse_io() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let project_root = sandbox.path();
    let global_id = "S0001-B001-T01";

    // 1. Read missing (should return default)
    let pulse = TaskPulse::read(&project_root, global_id).unwrap();
    assert_eq!(pulse, TaskPulse::default());

    // 2. Write and Read
    let pulse = TaskPulse {
        context: Some(PulseContext {
            failure_count: 1,
            ..Default::default()
        }),
        ..Default::default()
    };

    pulse.write(&project_root, global_id).unwrap();

    let read_back = TaskPulse::read(&project_root, global_id).unwrap();
    assert_eq!(pulse, read_back);

    // 3. Delete
    TaskPulse::delete(&project_root, global_id).unwrap();
    let after_delete = TaskPulse::read(&project_root, global_id).unwrap();
    assert_eq!(after_delete, TaskPulse::default());
}

#[test]
fn test_task_leasing() {
    let mut task = Task::default();
    let mut pulse = TaskPulse::default();

    // 1. Initially not leased
    assert!(!task.is_leased(&pulse));

    // 2. Lease acquisition
    assert!(task.lease_task(&mut pulse, "agent1", 100));
    assert!(task.is_leased(&pulse));
    assert_eq!(
        pulse
            .extra
            .get("lease")
            .and_then(|v| serde_json::from_value::<Lease>(v.clone()).ok())
            .unwrap()
            .agent,
        "agent1"
    );

    // 3. Renewal by same agent
    assert!(task.lease_task(&mut pulse, "agent1", 200));
    assert!(task.is_leased(&pulse));

    // 4. Acquisition attempt by different agent (fail if active)
    assert!(!task.lease_task(&mut pulse, "agent2", 100));

    // 5. Release
    task.release_lease(&mut pulse);
    assert!(!task.is_leased(&pulse));
    assert!(!pulse.extra.contains_key("lease"));

    // 6. Expired lease
    pulse.extra.insert(
        "lease".to_string(),
        serde_json::to_value(Lease {
            agent: "agent1".to_string(),
            expires_at_secs: 0, // Long ago
            ..Default::default()
        })
        .unwrap(),
    );
    assert!(!task.is_leased(&pulse));
    // Should allow acquisition by different agent because expired
    assert!(task.lease_task(&mut pulse, "agent2", 100));
}

#[test]
fn test_task_pulse_patch() {
    let mut p1 = TaskPulse::default();
    p1.extra.insert(
        "lease".to_string(),
        serde_json::to_value(Lease {
            agent: "a1".to_string(),
            expires_at_secs: 10,
            ..Default::default()
        })
        .unwrap(),
    );
    let mut ctx1 = PulseContext {
        phase: PulsePhase::Implementation,
        ..Default::default()
    };
    ctx1.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Ready).unwrap(),
    );
    p1.context = Some(ctx1);
    p1.extra
        .insert("key1".to_string(), serde_json::json!("val1"));

    let mut p2 = TaskPulse::default();
    p2.extra.insert(
        "lease".to_string(),
        serde_json::to_value(Lease {
            agent: "a2".to_string(),
            expires_at_secs: 20,
            ..Default::default()
        })
        .unwrap(),
    );
    let mut ctx2 = PulseContext {
        phase: PulsePhase::Inspection,
        failure_count: 5,
        ..Default::default()
    };
    ctx2.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::InProgress).unwrap(),
    );
    ctx2.extra.insert(
        "last_error".to_string(),
        serde_json::to_value(ErrorContext {
            message: "E1".to_string(),
            ..Default::default()
        })
        .unwrap(),
    );
    p2.context = Some(ctx2);
    p2.extra
        .insert("key2".to_string(), serde_json::json!("val2"));

    p1.patch(p2);

    // Verify lease
    assert_eq!(
        p1.extra
            .get("lease")
            .and_then(|v| serde_json::from_value::<Lease>(v.clone()).ok())
            .unwrap()
            .agent,
        "a2"
    );

    // Verify context
    let ctx = p1.context.unwrap();
    assert_eq!(
        ctx.extra
            .get("status")
            .and_then(|v| serde_json::from_value::<TaskStatus>(v.clone()).ok()),
        Some(TaskStatus::InProgress)
    );
    assert_eq!(ctx.phase, PulsePhase::Inspection);
    assert_eq!(
        ctx.extra
            .get("last_error")
            .and_then(|v| serde_json::from_value::<ErrorContext>(v.clone()).ok())
            .unwrap()
            .message,
        "E1"
    );
    assert_eq!(ctx.failure_count, 5);

    // Verify extra
    assert_eq!(p1.extra.get("key1").unwrap(), "val1");
    assert_eq!(p1.extra.get("key2").unwrap(), "val2");
}
