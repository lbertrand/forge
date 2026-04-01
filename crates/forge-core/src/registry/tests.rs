use super::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus};
use std::fs;
use std::io::Write;
use std::path::Path;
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
fn test_blueprint_serialization_includes_status() {
    let file = NamedTempFile::new().unwrap();
    let blueprint = Blueprint {
        id: "B0001".to_string(),
        title: "Test Blueprint".to_string(),
        specification: "S0001".to_string(),
        status: Some(BlueprintStatus::Approved),
        tasks: vec!["B0001-T01".to_string()],
    };

    write_blueprint(file.path(), &blueprint).unwrap();

    let content = std::fs::read_to_string(file.path()).unwrap();
    assert!(content.contains("\"status\""));
    assert!(!content.contains("\"tasks\""));
}

#[test]
fn test_dynamic_task_discovery() {
    let temp_dir = tempfile::tempdir().unwrap();
    let blueprint_dir = temp_dir.path().to_path_buf();
    let tasks_dir = blueprint_dir.join("tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();

    let manifest_path = blueprint_dir.join("manifest.json");
    let manifest_content = r#"{
        "id": "B0001",
        "title": "Test Blueprint",
        "specification": "S0001"
    }"#;
    std::fs::write(&manifest_path, manifest_content).unwrap();

    std::fs::write(tasks_dir.join("B0001-T01.json"), "{}").unwrap();
    std::fs::write(tasks_dir.join("B0001-T02.json"), "{}").unwrap();
    std::fs::write(tasks_dir.join("not-a-task.txt"), "{}").unwrap();

    let blueprint = read_blueprint(&manifest_path).unwrap();

    assert!(blueprint.tasks.contains(&"B0001-T01".to_string()));
    assert!(blueprint.tasks.contains(&"B0001-T02".to_string()));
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
                "file": "forge/specifications/S0001.md",
                "blueprint": "B0001"
            }
        ]
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let manifest = read_manifest(file.path()).unwrap();
    assert_eq!(manifest.project, "Forge");
    assert_eq!(manifest.specifications.len(), 1);
    assert_eq!(manifest.specifications[0].id, "S0001");
}

#[test]
fn test_manifest_production_schedule() {
    let mut file = NamedTempFile::new().unwrap();
    let content = r#"{
        "project": "Forge",
        "version": "0.1.0",
        "production_schedule": ["S0011", "S0012"],
        "specifications": []
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let manifest = read_manifest(file.path()).unwrap();
    assert_eq!(
        manifest.production_schedule,
        Some(vec!["S0011".to_string(), "S0012".to_string()])
    );

    // Test default/missing
    let content_no_schedule = r#"{
        "project": "Forge",
        "version": "0.1.0",
        "specifications": []
    }"#;
    let mut file_no_schedule = NamedTempFile::new().unwrap();
    file_no_schedule
        .write_all(content_no_schedule.as_bytes())
        .unwrap();
    let manifest_no_schedule = read_manifest(file_no_schedule.path()).unwrap();
    assert_eq!(manifest_no_schedule.production_schedule, None);
}

#[test]
fn test_read_task_success() {
    let mut file = NamedTempFile::new().unwrap();
    let content = r#"{
        "id": "B0001-T01",
        "blueprint": "B0001",
        "title": "Test Task",
        "status": "PENDING",
        "depends_on": [],
        "blocks": ["B0001-T02"],
        "ears_requirements": ["The system shall work."]
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let task = read_task(file.path()).unwrap();
    assert_eq!(task.id, "B0001-T01");
    assert_eq!(task.blueprint, "B0001");
    assert_eq!(task.status, TaskStatus::Pending);
    assert_eq!(task.blocks, vec!["B0001-T02"]);
}

#[test]
fn test_write_task_with_promotion() {
    let temp_dir = tempdir().unwrap();
    let repo_path = temp_dir.path();

    // Init git repo
    let _ = std::process::Command::new("git")
        .arg("init")
        .current_dir(repo_path)
        .output()
        .unwrap();

    let task_path = repo_path.join("task.json");
    let mut task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };

    // Initial write
    write_task(&task_path, &task).unwrap();

    // Promote status
    task.status = TaskStatus::Ready;
    write_task(&task_path, &task).unwrap();

    let read_back = read_task(&task_path).unwrap();
    assert_eq!(read_back.status, TaskStatus::Ready);

    // Verify commit happened (should have at least one commit)
    let log = std::process::Command::new("git")
        .arg("log")
        .arg("--oneline")
        .current_dir(repo_path)
        .output()
        .unwrap();
    let log_str = String::from_utf8_lossy(&log.stdout);
    assert!(log_str.contains("docs(T1): promote to READY"));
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
    assert_eq!(ProjectPhase::Bootstrapping.to_string(), "BOOTSTRAPPING");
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
    let task_id = "T1";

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

    // 4. Delete non-existent
    TaskPulse::delete(project_root, task_id).unwrap();
}

#[test]
fn test_task_pulse_patch_edge_cases_boost() {
    let mut p1 = TaskPulse::default();
    let p2 = TaskPulse {
        context: Some(PulseContext {
            current_phase: "P2".to_string(),
            planned_steps: vec!["S1".to_string()],
            ..Default::default()
        }),
        ..Default::default()
    };
    p1.patch(p2);
    assert_eq!(p1.context.as_ref().unwrap().current_phase, "P2");
    assert_eq!(p1.context.as_ref().unwrap().planned_steps, vec!["S1"]);

    // Test deduplication with data (covered by lines 202, 250)
    let mut p3 = TaskPulse {
        findings: vec![Finding {
            agent: "A".to_string(),
            data: Some(serde_json::json!({"x": 1})),
            ..Default::default()
        }],
        ..Default::default()
    };
    let p4 = TaskPulse {
        findings: vec![Finding {
            agent: "A".to_string(),
            data: Some(serde_json::json!({"x": 1})),
            ..Default::default()
        }],
        ..Default::default()
    };
    p3.patch(p4);
    assert_eq!(p3.findings.len(), 1);
}

#[test]
fn test_task_pulse_patch_comprehensive() {
    let mut p1 = TaskPulse {
        context: Some(PulseContext {
            current_phase: "P1".to_string(),
            completed_steps: vec!["S1".to_string()],
            ..Default::default()
        }),
        ..Default::default()
    };

    let p2 = TaskPulse {
        lease: Some(Lease {
            agent: "A1".to_string(),
            ..Default::default()
        }),
        context: Some(PulseContext {
            current_phase: "P2".to_string(),
            completed_steps: vec!["S2".to_string()],
            planned_steps: vec!["S3".to_string()],
            failure_count: 5,
            ..Default::default()
        }),
        checkpoints: vec![Checkpoint {
            description: "C1".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            insight: "L1".to_string(),
            ..Default::default()
        }],
        findings: vec![Finding {
            details: "F1".to_string(),
            ..Default::default()
        }],
        review: Some(ReviewPackage {
            summary: "R1".to_string(),
            ..Default::default()
        }),
    };

    p1.patch(p2);

    assert_eq!(p1.lease.unwrap().agent, "A1");
    let ctx = p1.context.unwrap();
    assert_eq!(ctx.current_phase, "P2");
    assert_eq!(ctx.completed_steps, vec!["S1", "S2"]);
    assert_eq!(ctx.planned_steps, vec!["S3"]);
    assert_eq!(ctx.failure_count, 5);
    assert_eq!(p1.checkpoints.len(), 1);
    assert_eq!(p1.memory.len(), 1);
    assert_eq!(p1.findings.len(), 1);
    assert_eq!(p1.review.unwrap().summary, "R1");
}

#[test]
fn test_task_pulse_patch_deduplication() {
    let mut p1 = TaskPulse {
        context: Some(PulseContext {
            completed_steps: vec!["S1".to_string()],
            ..Default::default()
        }),
        checkpoints: vec![Checkpoint {
            description: "C1".to_string(),
            phase: "IMPLEMENTATION".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            insight: "L1".to_string(),
            category: "technical".to_string(),
            ..Default::default()
        }],
        findings: vec![Finding {
            details: "F1".to_string(),
            verdict: "SUCCESS".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let p2 = TaskPulse {
        context: Some(PulseContext {
            completed_steps: vec!["S1".to_string(), "S2".to_string()],
            planned_steps: vec!["S3".to_string()],
            ..Default::default()
        }),
        checkpoints: vec![
            Checkpoint {
                description: "C1".to_string(),
                phase: "IMPLEMENTATION".to_string(),
                ..Default::default()
            },
            Checkpoint {
                description: "C2".to_string(),
                phase: "IMPLEMENTATION".to_string(),
                ..Default::default()
            },
        ],
        memory: vec![
            Lesson {
                insight: "L1".to_string(),
                category: "technical".to_string(),
                ..Default::default()
            },
            Lesson {
                insight: "L2".to_string(),
                category: "technical".to_string(),
                ..Default::default()
            },
        ],
        findings: vec![
            Finding {
                details: "F1".to_string(),
                verdict: "SUCCESS".to_string(),
                ..Default::default()
            },
            Finding {
                details: "F2".to_string(),
                verdict: "SUCCESS".to_string(),
                ..Default::default()
            },
        ],
        review: Some(ReviewPackage {
            summary: "R1".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };

    p1.patch(p2);

    let ctx = p1.context.unwrap();
    assert_eq!(ctx.completed_steps, vec!["S1", "S2"]);
    assert_eq!(ctx.planned_steps, vec!["S3"]);
    assert_eq!(p1.checkpoints.len(), 2);
    assert_eq!(p1.memory.len(), 2);
    assert_eq!(p1.findings.len(), 2);
    assert_eq!(p1.review.unwrap().summary, "R1");
}

#[test]
fn test_task_pulse_patch_deduplication_different_timestamps() {
    let mut p1 = TaskPulse {
        findings: vec![Finding {
            agent: "agent1".to_string(),
            timestamp_secs: 100,
            verdict: "PASS".to_string(),
            details: "Finding 1".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            agent: "agent1".to_string(),
            timestamp_secs: 100,
            insight: "Insight 1".to_string(),
            category: "technical".to_string(),
        }],
        checkpoints: vec![Checkpoint {
            timestamp_secs: 100,
            phase: "IMPLEMENTATION".to_string(),
            description: "Checkpoint 1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let p2 = TaskPulse {
        findings: vec![Finding {
            agent: "agent1".to_string(),
            timestamp_secs: 200, // Different timestamp
            verdict: "PASS".to_string(),
            details: "Finding 1".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            agent: "agent1".to_string(),
            timestamp_secs: 200, // Different timestamp
            insight: "Insight 1".to_string(),
            category: "technical".to_string(),
        }],
        checkpoints: vec![Checkpoint {
            timestamp_secs: 200, // Different timestamp
            phase: "IMPLEMENTATION".to_string(),
            description: "Checkpoint 1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };

    p1.patch(p2);

    // If deduplication is working based on content ignoring timestamp, len should be 1.
    // Currently, it's expected to be 2 because they are not "equal" according to PartialEq.
    assert_eq!(
        p1.findings.len(),
        1,
        "Findings should be deduplicated even with different timestamps"
    );
    assert_eq!(
        p1.memory.len(),
        1,
        "Lessons should be deduplicated even with different timestamps"
    );
    assert_eq!(
        p1.checkpoints.len(),
        1,
        "Checkpoints should be deduplicated even with different timestamps"
    );
}

#[test]
fn test_task_lease_renew() {
    let mut task = Task::default();
    let mut pulse = TaskPulse::default();

    // 1. Acquire
    assert!(task.lease_task(&mut pulse, "agent1", 100));

    // 2. Renew
    assert!(task.lease_task(&mut pulse, "agent1", 200));

    // 3. Expired renew by another
    pulse.lease.as_mut().unwrap().expires_at_secs = 0;
    assert!(task.lease_task(&mut pulse, "agent2", 100));
    assert_eq!(pulse.lease.as_ref().unwrap().agent, "agent2");
}

#[test]
fn test_task_lease_comprehensive() {
    let mut task = Task::default();
    let mut pulse = TaskPulse::default();

    // 1. Acquire
    assert!(task.lease_task(&mut pulse, "agent1", 100));
    assert!(task.is_leased(&pulse));

    // 2. Another agent attempts to lease (fails)
    assert!(!task.lease_task(&mut pulse, "agent2", 100));
    assert_eq!(pulse.lease.as_ref().unwrap().agent, "agent1");

    // 3. Release
    task.release_lease(&mut pulse);
    assert!(!task.is_leased(&pulse));
    assert!(pulse.lease.is_none());

    // 4. Acquire by another
    assert!(task.lease_task(&mut pulse, "agent2", 100));
    assert_eq!(pulse.lease.as_ref().unwrap().agent, "agent2");
}

#[test]
fn test_toon_serialization_roundtrip() {
    let task = Task {
        id: "B0011-T01".to_string(),
        blueprint: "B0011".to_string(),
        title: "Test Task".to_string(),
        status: TaskStatus::Ready,
        depends_on: vec![],
        blocks: vec!["B0011-T02".to_string()],
        ears_requirements: vec!["The system shall work.".to_string()],
        bdd_scenarios: vec![],
        ..Default::default()
    };

    let encoded = toon_format::encode_default(&task).unwrap();
    let decoded: Task = toon_format::decode_default(&encoded).unwrap();
    assert_eq!(task, decoded);

    // Test with file IO
    let file = NamedTempFile::new().unwrap();
    write_task(file.path(), &task).unwrap();
    let read_back = read_task(file.path()).unwrap();
    assert_eq!(task, read_back);
}

#[test]
fn test_write_task_outside_git() {
    let temp = tempdir().unwrap();
    let task_path = temp.path().join("T1.json");
    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    // First write to create it
    write_task(&task_path, &task).unwrap();

    // Update status to trigger promotion logic
    let mut updated = task.clone();
    updated.status = TaskStatus::InProgress;

    // Should NOT panic even if not in git repo
    assert!(write_task(&task_path, &updated).is_ok());
}

#[test]
fn test_task_pulse_read_corrupt() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let pulse_dir = path.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();
    fs::write(pulse_dir.join("T1.json"), "CORRUPT").unwrap();

    let res = TaskPulse::read(path, "T1");
    assert!(res.is_err());
}

#[test]
fn test_task_pulse_write_fail() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    // Make it a file instead of dir to trigger error
    let pulse_dir = path.join("forge/.runtime/pulses");
    fs::create_dir_all(pulse_dir.parent().unwrap()).unwrap();
    fs::write(&pulse_dir, "NOT A DIR").unwrap();

    let pulse = TaskPulse::default();
    let res = pulse.write(path, "T1");
    assert!(res.is_err());
}

#[test]
fn test_blueprint_compute_status_task_read_fail() {
    let temp = tempdir().unwrap();
    let b_dir = temp.path().join("forge/registry/blueprints/B1");
    let tasks_dir = b_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    // Invalid JSON task
    fs::write(tasks_dir.join("T1.json"), "INVALID").unwrap();

    let blueprint = Blueprint {
        id: "B1".to_string(),
        ..Default::default()
    };

    let status = blueprint
        .compute_status(&b_dir.join("manifest.json"))
        .unwrap();
    // One task failed to read, should be treated as STUCK
    // StatusEngine::compute_blueprint_status with [Stuck] should return Implementation
    assert_eq!(status, BlueprintStatus::Implementation);
}

#[test]
fn test_blueprint_compute_status_from_explicit_field() {
    let b = Blueprint {
        status: Some(BlueprintStatus::Draft),
        ..Default::default()
    };
    assert_eq!(
        b.compute_status(Path::new("any")).unwrap(),
        BlueprintStatus::Draft
    );

    let b2 = Blueprint {
        status: Some(BlueprintStatus::Proposed),
        ..Default::default()
    };
    assert_eq!(
        b2.compute_status(Path::new("any")).unwrap(),
        BlueprintStatus::Proposed
    );
}

#[test]
fn test_read_task_corrupt_json() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("corrupt.json");
    fs::write(&path, "{ invalid json }").unwrap();

    let res = read_task(&path);
    assert!(res.is_err());
}

#[test]
fn test_read_registry_path_exists_no_ext() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("registry.data");
    let task = crate::registry::Task {
        id: "T1".to_string(),
        ..Default::default()
    };
    fs::write(&path, serde_json::to_string(&task).unwrap()).unwrap();
    let res: anyhow::Result<crate::registry::Task> = crate::registry::utils::read_registry(&path);
    assert!(res.is_ok());
}

#[test]
fn test_read_registry_not_found() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("missing");
    let res: anyhow::Result<crate::registry::Task> = crate::registry::utils::read_registry(&path);
    assert!(res.is_err());
}

#[test]
fn test_read_registry_toon_explicit() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("test.toon");
    let task = crate::registry::Task {
        id: "T1".to_string(),
        ..Default::default()
    };
    fs::write(&path, toon_format::encode_default(&task).unwrap()).unwrap();
    let res: anyhow::Result<crate::registry::Task> = crate::registry::utils::read_registry(&path);
    assert!(res.is_ok());
    assert_eq!(res.unwrap().id, "T1");
}
