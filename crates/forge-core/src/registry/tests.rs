use super::*;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus};
use crate::registry::utils::read_registry;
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
        "depends_on": [],
        "blocks": ["T02"],
        "ears_requirements": ["The system shall work."]
    }"#;
    file.write_all(content.as_bytes()).unwrap();

    let task = read_task(file.path()).unwrap();
    assert_eq!(task.id, "T01");
    assert_eq!(task.blueprint, "B001");
    assert_eq!(task.specification, "S0001");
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
    let global_id = "S0001-B001-T01";

    // 1. Read missing (should return default)
    let pulse = TaskPulse::read(project_root, global_id).unwrap();
    assert_eq!(pulse, TaskPulse::default());

    // 2. Write and Read
    let mut pulse = TaskPulse::default();
    pulse.memory.push(Lesson {
        agent: "smith".to_string(),
        timestamp_secs: 100,
        insight: "test".to_string(),
        category: "technical".to_string(),
    });

    pulse.write(project_root, global_id).unwrap();

    let read_back = TaskPulse::read(project_root, global_id).unwrap();
    assert_eq!(pulse, read_back);

    // 3. Delete
    TaskPulse::delete(project_root, global_id).unwrap();
    let after_delete = TaskPulse::read(project_root, global_id).unwrap();
    assert_eq!(after_delete, TaskPulse::default());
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

#[test]
fn test_task_leasing() {
    let mut task = Task::default();
    let mut pulse = TaskPulse::default();

    // 1. Initially not leased
    assert!(!task.is_leased(&pulse));

    // 2. Lease acquisition
    assert!(task.lease_task(&mut pulse, "agent1", 100));
    assert!(task.is_leased(&pulse));
    assert_eq!(pulse.lease.as_ref().unwrap().agent, "agent1");

    // 3. Renewal by same agent
    assert!(task.lease_task(&mut pulse, "agent1", 200));
    assert!(task.is_leased(&pulse));

    // 4. Acquisition attempt by different agent (fail if active)
    assert!(!task.lease_task(&mut pulse, "agent2", 100));

    // 5. Release
    task.release_lease(&mut pulse);
    assert!(!task.is_leased(&pulse));
    assert!(pulse.lease.is_none());

    // 6. Expired lease
    pulse.lease = Some(Lease {
        agent: "agent1".to_string(),
        expires_at_secs: 0, // Long ago
    });
    assert!(!task.is_leased(&pulse));
    // Should allow acquisition by different agent because expired
    assert!(task.lease_task(&mut pulse, "agent2", 100));
}

#[test]
fn test_write_task_success() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("T1.json");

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
    let temp = tempdir().unwrap();
    let bp_dir = temp.path().join("spec/bp/tasks");
    fs::create_dir_all(&bp_dir).unwrap();
    let path = bp_dir.join("T2.json");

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
    assert_eq!(res.unwrap_err().to_string(), "DANGLING_REFERENCE");

    // 4. Success case
    fs::write(bp_dir.join("T1.json"), "{}").unwrap();
    write_task(&path, &t2, None).unwrap();
}

#[test]
fn test_patch_task_status_lock() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("T1.json");
    fs::write(&path, "{\"id\":\"T1\"}").unwrap();

    // Patch status should fail
    let patch = serde_json::json!({"status": "COMPLETED"});
    let res = patch_task(&path, patch, None);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("STATUS_FIELD_LOCKED"));

    // JSON Patch style
    let patch = serde_json::json!([{"op": "replace", "path": "/status", "value": "COMPLETED"}]);
    let res = patch_task(&path, patch, None);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("STATUS_FIELD_LOCKED"));
}

#[test]
fn test_task_status_not_persisted() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("T1.json");

    let t1 = Task {
        id: "T1".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };

    write_task(&path, &t1, None).unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(!content.contains("status"));
    assert!(!content.contains("COMPLETED"));
    
    // Read back should have default status (Pending) because no pulse
    let read_back = read_task(&path).unwrap();
    assert_eq!(read_back.status, TaskStatus::Pending);
}

#[test]
fn test_specification_io() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let content = "# Spec Content";

    // 1. Write spec
    write_specification(root, spec_id, content).unwrap();

    // 2. Setup manifest to include the spec
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: spec_id.to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    // 3. Read spec success
    let read_back = read_specification(root, spec_id).unwrap();
    assert_eq!(read_back, content);

    // 4. Read missing spec from manifest
    let res = read_specification(root, "S9999");
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("not found in manifest")
    );

    // 5. Read spec found in manifest but missing on disk
    let manifest2 = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S2".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest2).unwrap(),
    )
    .unwrap();
    let res2 = read_specification(root, "S2");
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("not found at"));
}

#[test]
fn test_blueprint_io() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let content = "# Blueprint Content";

    // 1. Write blueprint
    write_blueprint(root, spec_id, bp_id, content).unwrap();

    // 2. Read blueprint success
    let read_back = read_blueprint(root, spec_id, bp_id).unwrap();
    assert_eq!(read_back, content);

    // 3. Read missing blueprint
    let res = read_blueprint(root, spec_id, "B999");
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Error reading"));

    // 4. get_blueprint_data when no tasks dir
    let data = get_blueprint_data(root, spec_id, bp_id).unwrap();
    assert_eq!(data.id, bp_id);
    assert!(data.tasks.is_empty());
}

#[test]
fn test_task_pulse_patch() {
    let mut p1 = TaskPulse {
        lease: Some(Lease {
            agent: "a1".to_string(),
            expires_at_secs: 10,
        }),
        context: Some(PulseContext {
            status: Some(TaskStatus::Ready),
            current_phase: "P1".to_string(),
            completed_steps: vec!["S1".to_string()],
            planned_steps: vec!["S2".to_string()],
            ..Default::default()
        }),
        checkpoints: vec![Checkpoint {
            phase: "P1".to_string(),
            description: "C1".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            agent: "a1".to_string(),
            insight: "L1".to_string(),
            category: "cat1".to_string(),
            ..Default::default()
        }],
        findings: vec![Finding {
            agent: "a1".to_string(),
            verdict: "PASS".to_string(),
            details: "F1".to_string(),
            ..Default::default()
        }],
        review: None,
        ..Default::default()
    };

    let p2 = TaskPulse {
        lease: Some(Lease {
            agent: "a2".to_string(),
            expires_at_secs: 20,
        }),
        context: Some(PulseContext {
            status: Some(TaskStatus::InProgress),
            current_phase: "P2".to_string(),
            completed_steps: vec!["S1".to_string(), "S3".to_string()],
            planned_steps: vec!["S4".to_string()],
            assigned_role: Some(AgentRole::Smith),
            last_error: Some(ErrorContext {
                message: "E1".to_string(),
                ..Default::default()
            }),
            failure_count: 5,
            ..Default::default()
        }),
        checkpoints: vec![
            Checkpoint {
                phase: "P1".to_string(),
                description: "C1".to_string(),
                ..Default::default()
            }, // Duplicate
            Checkpoint {
                phase: "P2".to_string(),
                description: "C2".to_string(),
                ..Default::default()
            },
        ],
        memory: vec![Lesson {
            agent: "a2".to_string(),
            insight: "L2".to_string(),
            category: "cat2".to_string(),
            ..Default::default()
        }],
        findings: vec![Finding {
            agent: "a2".to_string(),
            verdict: "FAIL".to_string(),
            details: "F2".to_string(),
            ..Default::default()
        }],
        review: Some(ReviewPackage {
            verdict: "PASS".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };

    p1.patch(p2);

    // Verify lease
    assert_eq!(p1.lease.unwrap().agent, "a2");

    // Verify context
    let ctx = p1.context.unwrap();
    assert_eq!(ctx.status, Some(TaskStatus::InProgress));
    assert_eq!(ctx.current_phase, "P2");
    assert_eq!(
        ctx.completed_steps,
        vec!["S1".to_string(), "S3".to_string()]
    );
    assert_eq!(ctx.planned_steps, vec!["S4".to_string()]);
    assert_eq!(ctx.assigned_role, Some(AgentRole::Smith));
    assert_eq!(ctx.last_error.unwrap().message, "E1");
    assert_eq!(ctx.failure_count, 5);

    // Verify checkpoints (deduplicated)
    assert_eq!(p1.checkpoints.len(), 2);
    assert_eq!(p1.checkpoints[1].description, "C2");

    // Verify memory
    assert_eq!(p1.memory.len(), 2);
    assert_eq!(p1.memory[1].insight, "L2");

    // Verify findings
    assert_eq!(p1.findings.len(), 2);
    assert_eq!(p1.findings[1].details, "F2");

    // Verify review
    assert_eq!(p1.review.unwrap().verdict, "PASS");
}

#[test]
fn test_specification_status_mapping() {
    let mut spec = SpecificationEntry {
        id: "S1".to_string(),
        ..Default::default()
    };

    let statuses = vec![
        BlueprintStatus::Draft,
        BlueprintStatus::Proposed,
        BlueprintStatus::Approved,
        BlueprintStatus::Implementation,
        BlueprintStatus::Verified,
    ];

    for status in statuses {
        spec.blueprints = vec![BlueprintEntry {
            status: Some(status),
            ..Default::default()
        }];
        let spec_status = spec.compute_status();
        match status {
            BlueprintStatus::Draft => assert_eq!(spec_status, SpecificationStatus::Draft),
            BlueprintStatus::Proposed => assert_eq!(spec_status, SpecificationStatus::Proposed),
            BlueprintStatus::Approved => assert_eq!(spec_status, SpecificationStatus::Approved),
            BlueprintStatus::Implementation => {
                assert_eq!(spec_status, SpecificationStatus::Implementation)
            }
            BlueprintStatus::Verified => assert_eq!(spec_status, SpecificationStatus::Verified),
            _ => unreachable!(),
        }
    }
}

#[test]
fn test_gate_definition_equality() {
    let g1 = GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(0.95),
        ..Default::default()
    };
    let g2 = GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(0.95),
        ..Default::default()
    };
    let g3 = GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(0.90),
        ..Default::default()
    };
    let g4 = GateDefinition {
        command: "other".to_string(),
        threshold: Some(0.95),
        ..Default::default()
    };

    assert_eq!(g1, g2);
    assert_ne!(g1, g3);
    assert_ne!(g1, g4);

    // Test precision equality (1e-10)
    let g5 = GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(0.950000000001),
        ..Default::default()
    };
    assert_eq!(g1, g5);
}

#[test]
fn test_manifest_compute_status() {
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            status: Some(SpecificationStatus::Approved),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(manifest.compute_status(), ProjectPhase::Planning);
}

#[test]
fn test_read_registry_edge_cases() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // 1. Extension fallback (no .json exist, use original)
    let path = root.join("test.txt");
    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        specification: "S1".to_string(),
        title: "T".to_string(),
        ..Default::default()
    };
    fs::write(&path, serde_json::to_string(&task).unwrap()).unwrap();
    let res: Task = read_registry(&path).unwrap();
    assert_eq!(res.id, "T1");

    // 2. Invalid JSON
    fs::write(&path, "invalid").unwrap();
    let res2: anyhow::Result<Task> = read_registry(&path);
    assert!(res2.is_err());

    // 3. Missing file
    let res3: anyhow::Result<Task> = read_registry(&root.join("missing"));
    assert!(res3.is_err());
}

#[test]
fn test_get_validator_for_path() {
    let temp = tempdir().unwrap();
    let forge_dir = temp.path().join("forge");
    std::fs::create_dir_all(&forge_dir).unwrap();

    let validator = utils::get_validator_for_path(temp.path()).unwrap();
    assert_eq!(
        validator.schema_dir(),
        temp.path().join("forge/assets/schemas")
    );
}
