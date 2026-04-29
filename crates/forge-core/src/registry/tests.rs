use super::*;
use crate::pure::task_machine::{
    BlueprintStatus, ProjectPhase, PulsePhase, SpecificationStatus, TaskStatus,
};
use crate::registry::manifest::TaskEntry;
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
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
    let pulse = TaskPulse {
        context: Some(PulseContext {
            failure_count: 1,
            ..Default::default()
        }),
        ..Default::default()
    };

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
fn test_blueprint_compute_status_from_tasks() {
    let b = BlueprintEntry {
        tasks: vec![TaskEntry {
            id: "T1".to_string(),
            computed_status: TaskStatus::Completed,
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(b.compute_status(), BlueprintStatus::Verified);

    let b2 = BlueprintEntry {
        tasks: vec![TaskEntry {
            id: "T1".to_string(),
            computed_status: TaskStatus::InProgress,
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(b2.compute_status(), BlueprintStatus::Implementation);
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
fn test_task_schema_forbids_status_and_findings() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    // Setup standard hierarchy so SchemaValidator can find the schema
    let schema_dir = root.join("forge/assets/schemas");
    fs::create_dir_all(&schema_dir).unwrap();

    // Copy the real task schema
    let real_schema_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("forge/assets/schemas/task.json");
    fs::copy(real_schema_path, schema_dir.join("task.json")).unwrap();

    let task_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let path = task_dir.join("T01.json");

    // Attempt to write a task with "status" field via raw JSON (to bypass Rust struct skip)
    let task_with_status = serde_json::json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T1",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": [],
        "status": "READY"
    });

    let tx = AtomicTransaction::new(&path);
    let res = tx.execute(|t: &mut serde_json::Value| {
        *t = task_with_status;
        Ok(())
    });

    assert!(
        res.is_err(),
        "Writing task with 'status' should fail validation"
    );
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Validation failed for task")
    );

    // Attempt to write a task with "findings" field
    let task_with_findings = serde_json::json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T1",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": [],
        "findings": []
    });

    let res2 = tx.execute(|t: &mut serde_json::Value| {
        *t = task_with_findings;
        Ok(())
    });

    assert!(
        res2.is_err(),
        "Writing task with 'findings' should fail validation"
    );
    assert!(
        res2.unwrap_err()
            .to_string()
            .contains("Validation failed for task")
    );
}

#[test]
fn test_task_struct_denies_unknown_fields() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("T1.json");

    // Manually write a JSON with an unknown field
    let task_json = serde_json::json!({
        "id": "T1",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T1",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": [],
        "unknown_field": "some value"
    });
    fs::write(&path, serde_json::to_string(&task_json).unwrap()).unwrap();

    // read_task should fail because of deny_unknown_fields
    let res = read_task(&path);
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("unknown field `unknown_field`")
    );

    // Even "status" or "findings" should fail if they are in the JSON file
    let task_with_status = serde_json::json!({
        "id": "T1",
        "blueprint": "B001",
        "specification": "S0001",
        "title": "T1",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": [],
        "status": "READY"
    });
    fs::write(&path, serde_json::to_string(&task_with_status).unwrap()).unwrap();
    let res2 = read_task(&path);
    assert!(res2.is_err());
    assert!(
        res2.unwrap_err()
            .to_string()
            .contains("unknown field `status`")
    );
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

#[test]
fn test_specification_status_mapping() {
    let mut spec = SpecificationEntry {
        id: "S1".to_string(),
        ..Default::default()
    };

    let statuses = vec![
        TaskStatus::Pending,
        TaskStatus::InProgress,
        TaskStatus::Completed,
    ];

    for status in statuses {
        spec.blueprints = vec![BlueprintEntry {
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                computed_status: status,
                ..Default::default()
            }],
            ..Default::default()
        }];
        let spec_status = spec.compute_status();
        match status {
            TaskStatus::Pending => assert_eq!(spec_status, SpecificationStatus::Approved),
            TaskStatus::InProgress => assert_eq!(spec_status, SpecificationStatus::Implementation),
            TaskStatus::Completed => assert_eq!(spec_status, SpecificationStatus::Verified),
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
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    computed_status: TaskStatus::InProgress,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(manifest.compute_status(), ProjectPhase::Implementation);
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
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": task.title,
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&path, serde_json::to_string(&task_json).unwrap()).unwrap();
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
fn test_pulse_primacy_in_get_task_status() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let task_dir = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join(format!("{}.json", task_id));

    // Task file says PENDING
    let task_json = serde_json::json!({
        "id": task_id,
        "title": "Test Task",
        "status": "PENDING"
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    // Pulse says READY
    let mut pulse = TaskPulse::default();
    let mut ctx = PulseContext::default();
    ctx.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Ready).unwrap(),
    );
    pulse.context = Some(ctx);
    pulse.write(project_root, &global_id).unwrap();

    // Verify Pulse Primacy
    let status = crate::registry::task::get_task_status(&task_path, &global_id);
    assert_eq!(
        status,
        TaskStatus::Ready,
        "get_task_status MUST prefer pulse.json status over task file status"
    );
}

#[test]
fn test_manifest_serialization_removes_status() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    // Create a manifest JSON with status fields (simulating old version)
    let old_manifest_json = serde_json::json!({
        "project": "Test",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S1",
                "title": "S1",
                "status": "APPROVED",
                "blueprints": [
                    {
                        "id": "B1",
                        "title": "B1",
                        "status": "APPROVED",
                        "tasks": [
                            {
                                "id": "T1",
                                "title": "T1",
                                "status": "IN_PROGRESS"
                            }
                        ]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&old_manifest_json).unwrap(),
    )
    .unwrap();

    // Create the task file so it can be 'found' by populate_computed_statuses (as Pending)
    let task_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&task_dir).unwrap();
    fs::write(task_dir.join("T1.json"), "{}").unwrap();

    // Read manifest
    let manifest = read_manifest(&manifest_path).unwrap();

    // Write manifest back
    write_manifest(&manifest_path, &manifest).unwrap();

    // Read raw JSON and verify status fields are gone
    let new_content = fs::read_to_string(&manifest_path).unwrap();
    let new_json: serde_json::Value = serde_json::from_str(&new_content).unwrap();

    let spec = &new_json["specifications"][0];
    assert!(
        spec.get("status").is_none(),
        "Specification status should be removed from disk"
    );

    let bp = &spec["blueprints"][0];
    assert!(
        bp.get("status").is_none(),
        "Blueprint status should be removed from disk"
    );

    // Task status SHOULD be preserved in manifest as durable authority (S0012)
    let task = &bp["tasks"][0];
    assert!(
        task.get("status").is_some(),
        "Task status should be preserved in manifest"
    );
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

#[test]
fn test_get_task_status_pulse_primacy() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    // 1. Setup task file with status PENDING
    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join(format!("{}.json", task_id));

    let task = Task {
        id: task_id.to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": task.title,
        "depends_on": [],
        "blocks": [],
        "ears_requirements": ["Requirement 1"]
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    // 2. Setup pulse file with status READY
    let pulse_dir = root.join("forge/.runtime/tasks").join(&global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_path = pulse_dir.join("pulse.json");

    let pulse = TaskPulse {
        context: Some(PulseContext {
            extra: {
                let mut map = std::collections::BTreeMap::new();
                map.insert(
                    "status".to_string(),
                    serde_json::to_value(TaskStatus::Ready).unwrap(),
                );
                map
            },
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(&pulse_path, serde_json::to_string(&pulse).unwrap()).unwrap();

    // 3. Verify get_task_status returns READY
    let status = get_task_status(&task_path, &global_id);
    assert_eq!(status, TaskStatus::Ready);
}

#[test]
fn test_manifest_populate_statuses() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    // 1. Setup task file (no status)
    let task_dir = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join(format!("{}.json", task_id));

    let task_json = serde_json::json!({
        "id": task_id,
        "title": "T1",
        "blueprint": bp_id,
        "specification": spec_id,
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    // 2. Setup pulse file with status COMPLETED
    let pulse_dir = root.join("forge/.runtime/tasks").join(&global_id);
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse_path = pulse_dir.join("pulse.json");

    let pulse = TaskPulse {
        context: Some(PulseContext {
            extra: {
                let mut map = std::collections::BTreeMap::new();
                map.insert(
                    "status".to_string(),
                    serde_json::to_value(TaskStatus::Completed).unwrap(),
                );
                map
            },
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(&pulse_path, serde_json::to_string(&pulse).unwrap()).unwrap();

    // 3. Setup manifest
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Test",
        "version": "0.1.0",
        "specifications": [
            {
                "id": spec_id,
                "title": "S1",
                "blueprints": [
                    {
                        "id": bp_id,
                        "title": "B1",
                        "tasks": [
                            { "id": task_id, "title": "T1" }
                        ]
                    }
                ]
            }
        ]
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // 4. Read manifest (should call populate_computed_statuses)
    let manifest = read_manifest(&manifest_path).unwrap();

    // 5. Verify statuses
    let spec = &manifest.specifications[0];
    let bp = &spec.blueprints[0];
    let task_entry = &bp.tasks[0];

    assert_eq!(task_entry.computed_status, TaskStatus::Completed);
    assert_eq!(bp.computed_status, BlueprintStatus::Verified);
    assert_eq!(spec.computed_status, SpecificationStatus::Verified);
}
