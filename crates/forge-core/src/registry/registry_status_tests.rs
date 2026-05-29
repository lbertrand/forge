use crate::registry::*;
use crate::registry::utils::read_registry;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus, SpecificationStatus};
use crate::sandbox::Sandbox;
use tempfile::tempdir;
use std::fs;

#[test]
fn test_specification_compute_status_exhaustive() {
    let mut spec = SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![],
        ..Default::default()
    };

    // Empty blueprints, default to Draft
    assert_eq!(spec.compute_status(), SpecificationStatus::Draft);

    // BLUEPRINT STATUSES
    let statuses = vec![
        TaskStatus::Pending,
        TaskStatus::InProgress,
        TaskStatus::Completed,
    ];

    for status in statuses {
        spec.blueprints = vec![BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                computed_status: status,
                ..Default::default()
            }],
            ..Default::default()
        }];
        let expected = match status {
            TaskStatus::Pending => SpecificationStatus::Approved,
            TaskStatus::InProgress => SpecificationStatus::Implementation,
            TaskStatus::Completed => SpecificationStatus::Verified,
            _ => unreachable!(),
        };
        assert_eq!(spec.compute_status(), expected);
    }

    // Multiple blueprints, min rank (Draft wins)
    spec.blueprints = vec![
        BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                computed_status: TaskStatus::Completed,
                ..Default::default()
            }],
            ..Default::default()
        },
        BlueprintEntry {
            id: "B2".to_string(),
            tasks: vec![TaskEntry {
                id: "T2".to_string(),
                computed_status: TaskStatus::Pending,
                ..Default::default()
            }],
            ..Default::default()
        },
    ];
    assert_eq!(spec.compute_status(), SpecificationStatus::Approved);

    // Test rank comparison equality (verified <= verified)
    spec.blueprints = vec![
        BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                computed_status: TaskStatus::Completed,
                ..Default::default()
            }],
            ..Default::default()
        },
        BlueprintEntry {
            id: "B2".to_string(),
            tasks: vec![TaskEntry {
                id: "T2".to_string(),
                computed_status: TaskStatus::Completed,
                ..Default::default()
            }],
            ..Default::default()
        },
    ];
    assert_eq!(spec.compute_status(), SpecificationStatus::Verified);

    // All deprecated -> Deprecated
    spec.blueprints = vec![BlueprintEntry {
        id: "B1".to_string(),
        tasks: vec![TaskEntry {
            id: "T1".to_string(),
            computed_status: TaskStatus::Deprecated,
            ..Default::default()
        }],
        ..Default::default()
    }];
    assert_eq!(spec.compute_status(), SpecificationStatus::Deprecated);
}

#[test]
fn test_gate_definition_eq_exhaustive() {
    let mut g1 = GateDefinition {
        command: "ls".to_string(),
        threshold: Some(0.95),
        ..Default::default()
    };
    let mut g2 = g1.clone();
    assert_eq!(g1, g2);

    g2.command = "dir".to_string();
    assert_ne!(g1, g2);
    g2.command = "ls".to_string();

    g2.threshold = Some(0.96);
    assert_ne!(g1, g2);

    // epsilon match
    g2.threshold = Some(0.95 + f64::EPSILON / 2.0);
    assert_eq!(g1, g2);

    // relative match
    g2.threshold = Some(0.95 * (1.0 + 1e-12));
    assert_eq!(g1, g2);

    g2.threshold = None;
    assert_ne!(g1, g2);

    g1.threshold = None;
    assert_eq!(g1, g2);

    // Match arm _ => false
    let g_some = GateDefinition {
        threshold: Some(1.0),
        ..Default::default()
    };
    let g_none = GateDefinition {
        threshold: None,
        ..Default::default()
    };
    assert!(!(g_some == g_none));
    assert!(!(g_none == g_some));
}

#[test]
    fn test_get_task_status_fallbacks() {
        let temp = tempdir().unwrap();
        let root = temp.path();

        // Setup forge structure so find_forge_root_from works
        let forge_dir = root.join("forge");
        fs::create_dir_all(&forge_dir).unwrap();

        let task_path =
            forge_dir.join("registry/specifications/S0001/blueprints/B001/tasks/T99.md");
        fs::create_dir_all(task_path.parent().unwrap()).unwrap();

        // 1. File does not exist -> Pending
        let status = get_task_status(&task_path, "S0001-B001-T99");
        assert_eq!(
            status,
            TaskStatus::Pending,
            "Non-existent file should be PENDING"
        );

        // 2. File exists, but not in manifest or pulse -> Proposed
        fs::write(&task_path, "{}").unwrap();
        let status = get_task_status(&task_path, "S0001-B001-T99");
        assert_eq!(
            status,
            TaskStatus::Proposed,
            "Existent file not in manifest/pulse should be PROPOSED"
        );
    }

#[test]
fn test_get_task_status_terminal_states() {
    let sandbox = crate::sandbox::Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let task_path = root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks")
        .join(format!("{}.md", task_id));
    sandbox
        .write_file(task_path.strip_prefix(&root).unwrap(), "# T1: Title")
        .unwrap();

    // 1. COMPLETED in manifest -> COMPLETED
    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: spec_id.to_string(),
            blueprints: vec![BlueprintEntry {
                id: bp_id.to_string(),
                tasks: vec![TaskEntry {
                    id: task_id.to_string(),
                    status: TaskStatus::Completed,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();
    assert_eq!(
        crate::registry::task::get_task_status(&task_path, &global_id),
        TaskStatus::Completed
    );

    // 2. DEAD-LETTER in manifest -> DeadLetter
    let mut manifest_dl = manifest.clone();
    manifest_dl.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest_dl).unwrap(),
        )
        .unwrap();
    assert_eq!(
        crate::registry::task::get_task_status(&task_path, &global_id),
        TaskStatus::DeadLetter
    );

    // 3. DEPRECATED in manifest -> Deprecated
    let mut manifest_dep = manifest.clone();
    manifest_dep.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest_dep).unwrap(),
        )
        .unwrap();
    assert_eq!(
        crate::registry::task::get_task_status(&task_path, &global_id),
        TaskStatus::Deprecated
    );
}

#[test]
fn test_get_task_status_pulse_primacy() {
    let sandbox = crate::sandbox::Sandbox::new();
    sandbox.init_git().unwrap();
    let project_root = sandbox.path();

    // Create forge registry structure
    let tasks_dir = project_root.join("forge/registry/specifications/S0012/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let task_path = tasks_dir.join("T01.md");
    let task_content = "# T01: Test Task\n\n## 1. EARS REQUIREMENTS\n- Req 1\n";
    fs::write(&task_path, task_content).unwrap();

    // Create pulse.json with READY status
    let pulse_dir = project_root.join("forge/_runtime/tasks/S0012-B001-T01");
    fs::create_dir_all(&pulse_dir).unwrap();

    let pulse = TaskPulse {
        context: Some(PulseContext {
            status: Some(TaskStatus::Ready),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    // Test get_task_status
    let status = crate::registry::task::get_task_status(&task_path, "S0012-B001-T01");
    assert_eq!(status, TaskStatus::Ready);
}

#[test]
fn test_manifest_compute_status_comprehensive() {
    let mut manifest = Manifest::default();
    // 1. Empty specifications -> Idle
    assert_eq!(manifest.compute_status(), ProjectPhase::Idle);

    // 2. Draft specification -> Vision
    manifest.specifications.push(SpecificationEntry {
        id: "S1".to_string(),
        ..Default::default()
    });
    assert_eq!(manifest.compute_status(), ProjectPhase::Vision);

    // 3. Approved specification -> Planning
    manifest.specifications[0].blueprints.push(BlueprintEntry {
        id: "B1".to_string(),
        tasks: vec![TaskEntry {
            id: "T1".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(manifest.compute_status(), ProjectPhase::Planning);
}

#[test]
fn test_gate_definition_partial_eq_threshold() {
    let gate1 = crate::registry::manifest::GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(90.0),
        ..Default::default()
    };
    let gate2 = crate::registry::manifest::GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(90.0000000001),
        ..Default::default()
    };
    let gate3 = crate::registry::manifest::GateDefinition {
        command: "cmd".to_string(),
        threshold: Some(80.0),
        ..Default::default()
    };

    assert_eq!(gate1, gate2);
    assert_ne!(gate1, gate3);

    let gate_none = crate::registry::manifest::GateDefinition {
        command: "cmd".to_string(),
        threshold: None,
        ..Default::default()
    };
    assert_ne!(gate1, gate_none);
}

#[test]
fn test_manifest_computed_blueprint_status() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(project_root)
        .output()
        .unwrap();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0012",
                "title": "Industrial Flow",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "Enforcement",
                        "tasks": [
                            { "id": "T01", "title": "Task 1", "status": "COMPLETED" },
                            { "id": "T02", "title": "Task 2", "status": "COMPLETED" }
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

    // Create task files (without status)
    let tasks_dir = project_root.join("forge/registry/specifications/S0012/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    fs::write(tasks_dir.join("T01.md"), "# T01: Task 1\n").unwrap();
    fs::write(tasks_dir.join("T02.md"), "# T02: Task 2\n").unwrap();

    let manifest = read_manifest(&manifest_path).unwrap();
    let spec = &manifest.specifications[0];
    let bp = &spec.blueprints[0];

    assert_eq!(bp.computed_status, BlueprintStatus::Verified);
}

#[test]
fn test_patch_manifest_restrictions() {
    let temp = tempdir().unwrap();
    let manifest_path = temp.path().join("manifest.json");

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            { "id": "S0001", "title": "Test" }
        ],
        "config": {
            "modularity": { "max_file_lines": 500 }
        }
    });
    fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).unwrap(),
    )
    .unwrap();

    // Patching status should fail
    let patch = serde_json::json!([
        { "op": "replace", "path": "/specifications/0/status", "value": "APPROVED" }
    ]);
    let res = crate::registry::manifest::patch_manifest(&manifest_path, patch);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("RESTRICTED_PATH"));

    // Patching nested task status should also fail (S0012 2.1, T12)
    let patch_nested = serde_json::json!([
        { "op": "replace", "path": "/specifications/0/blueprints/0/tasks/0/status", "value": "APPROVED" }
    ]);
    let res_nested = crate::registry::manifest::patch_manifest(&manifest_path, patch_nested);
    assert!(res_nested.is_err());
    assert!(
        res_nested
            .unwrap_err()
            .to_string()
            .contains("RESTRICTED_PATH")
    );

    // Patching non-config/schedule should fail
    let patch2 = serde_json::json!([
        { "op": "replace", "path": "/project", "value": "New Name" }
    ]);
    let res2 = crate::registry::manifest::patch_manifest(&manifest_path, patch2);
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("ACCESS_DENIED"));
}

#[test]
fn test_read_manifest_multiple_specs_computed_status() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(project_root)
        .output()
        .unwrap();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "Spec 1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "BP 1",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "COMPLETED" }]
                    }
                ]
            },
            {
                "id": "S0002",
                "title": "Spec 2",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "BP 1",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "PENDING" }]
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

    // Create task file for S0001-B001-T01
    let b1_tasks = project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&b1_tasks).unwrap();
    fs::write(b1_tasks.join("T01.md"), "# T01").unwrap();

    let manifest = read_manifest(&manifest_path).unwrap();
    assert_eq!(manifest.specifications[0].id, "S0001");
    // S0001 has one task COMPLETED -> Verified
    assert_eq!(
        manifest.specifications[0].computed_status,
        crate::pure::task_machine::SpecificationStatus::Verified
    );

    assert_eq!(manifest.specifications[1].id, "S0002");
    // All tasks Pending -> Default Blueprint Status is Approved
    assert_eq!(
        manifest.specifications[1].computed_status,
        crate::pure::task_machine::SpecificationStatus::Approved
    );
}

#[test]
fn test_read_task_manifest_status_inconsistency() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(project_root)
        .output()
        .unwrap();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0012",
                "title": "Spec 1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "BP 1",
                        "tasks": [{ "id": "T10", "title": "Task 10", "status": "READY" }]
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

    let tasks_dir = project_root.join("forge/registry/specifications/S0012/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let task_path = tasks_dir.join("T10.md");
    fs::write(&task_path, "# T10").unwrap();

    // 1. Manifest says READY, no pulse. status should be READY.
    assert_eq!(
        crate::registry::task::get_task_status(&task_path, "S0012-B001-T10"),
        TaskStatus::Ready
    );

    // 2. Add pulse with IN_PROGRESS. status should be IN_PROGRESS.
    let pulse_dir = project_root.join("forge/_runtime/tasks/S0012-B001-T10");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    assert_eq!(
        crate::registry::task::get_task_status(&task_path, "S0012-B001-T10"),
        TaskStatus::InProgress
    );
}

#[test]
fn test_patch_manifest_restrictions_comprehensive() {
    let sandbox = crate::sandbox::Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();
    let manifest_path = root.join("forge/registry/manifest.json");

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            { "id": "S0001", "title": "Test" }
        ],
        "config": {
            "modularity": { "max_file_lines": 500 }
        }
    });
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

    // 1. Object-style patch (Merge Patch) - Restricted key "specifications"
    let patch_obj_fail = serde_json::json!({ "specifications": [] });
    let res = crate::registry::manifest::patch_manifest(&manifest_path, patch_obj_fail);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("RESTRICTED_PATH"));

    // 2. Object-style patch - Restricted key "project"
    let patch_obj_fail2 = serde_json::json!({ "project": "New" });
    let res2 = crate::registry::manifest::patch_manifest(&manifest_path, patch_obj_fail2);
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("ACCESS_DENIED"));

    // 3. Object-style patch - Allowed key "config"
    let patch_obj_ok = serde_json::json!({ "config": { "modularity": { "max_file_lines": 100 } } });
    crate::registry::manifest::patch_manifest(&manifest_path, patch_obj_ok)
        .expect("Should allow config patch");
    let updated = crate::registry::manifest::read_manifest(&manifest_path).unwrap();
    assert_eq!(updated.config.modularity.max_file_lines, 100);

    // 4. JSON Patch - Forbidden variants of status
    let forbidden_paths = vec![
        "/specifications/0/effective_status",
        "/specifications/0/computed_status",
        "/specifications/0/computed_phase",
    ];
    for path in forbidden_paths {
        let patch = serde_json::json!([{ "op": "replace", "path": path, "value": "VAL" }]);
        let res = crate::registry::manifest::patch_manifest(&manifest_path, patch);
        assert!(res.is_err(), "Path {} should be restricted", path);
    }
}

#[test]
fn test_ready_task_sorting_priority() {
    let sandbox = crate::sandbox::Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();
    let manifest_path = root.join("forge/registry/manifest.json");

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0012",
                "title": "Spec 1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "BP 1",
                        "tasks": [
                            { "id": "T10", "title": "T10", "status": "READY" },
                            { "id": "T11", "title": "T11", "status": "READY" }
                        ]
                    }
                ]
            }
        ],
        "production_schedule": ["S0012-B001-T11", "S0012-B001-T10"]
    });
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

    let manifest = read_manifest(&manifest_path).unwrap();
    let resolver_map = manifest.to_resolver_map();
    let ready_ids: Vec<String> = vec!["S0012-B001-T10".to_string(), "S0012-B001-T11".to_string()];

    let sorted =
        crate::pure::graph_solver::DependencyResolver::sort_tasks_for_execution_with_schedule(
            &ready_ids,
            &resolver_map,
            &manifest.production_schedule,
        );

    assert_eq!(sorted[0], "S0012-B001-T11");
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
fn test_blueprint_compute_status_task_read_fail() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();

    sandbox
        .create_dir("forge/registry/specifications/S0001/blueprints/B001/tasks")
        .unwrap();

    // Invalid Markdown task (though from_markdown is very lenient)
    sandbox
        .write_file(
            "forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md",
            "INVALID",
        )
        .unwrap();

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
fn test_pulse_primacy_in_get_task_status() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let project_root = sandbox.path();
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let task_path = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks")
        .join(format!("{}.md", task_id));

    sandbox
        .write_file(
            task_path.strip_prefix(&project_root).unwrap(),
            format!("# {}: Test Task", task_id),
        )
        .unwrap();

    // Pulse says READY
    let mut pulse = TaskPulse::default();
    let mut ctx = PulseContext::default();
    ctx.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Ready).unwrap(),
    );
    pulse.context = Some(ctx);
    pulse.write(&project_root, &global_id).unwrap();

    // Verify Pulse Primacy
    let status = crate::registry::task::get_task_status(&task_path, &global_id);
    assert_eq!(
        status,
        TaskStatus::Ready,
        "get_task_status MUST prefer pulse.json status over task file status"
    );
}

#[test]
fn test_manifest_populate_statuses() {
    let sandbox = Sandbox::new();
    sandbox.init_git().unwrap();
    let root = sandbox.path();
    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    // 1. Setup task file (no status)
    sandbox
        .write_file(
            format!(
                "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
                spec_id, bp_id, task_id
            ),
            format!("# {}: T1", task_id),
        )
        .unwrap();

    // 2. Setup pulse file with status COMPLETED
    let mut pulse = TaskPulse::default();
    let mut ctx = PulseContext::default();
    ctx.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Completed).unwrap(),
    );
    pulse.context = Some(ctx);
    pulse.write(&root, &global_id).unwrap();

    // 3. Setup manifest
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
    sandbox
        .write_file(
            "forge/registry/manifest.json",
            serde_json::to_string(&manifest_json).unwrap(),
        )
        .unwrap();

    // 4. Read manifest (should call populate_computed_statuses)
    let manifest_path = root.join("forge/registry/manifest.json");
    let manifest = read_manifest(&manifest_path).unwrap();

    // 5. Verify statuses
    let spec = &manifest.specifications[0];
    let bp = &spec.blueprints[0];
    let task_entry = &bp.tasks[0];

    assert_eq!(task_entry.computed_status, TaskStatus::Completed);
    assert_eq!(bp.computed_status, BlueprintStatus::Verified);
    assert_eq!(spec.computed_status, SpecificationStatus::Verified);
}

#[test]
fn test_truth_chain_pulse_over_manifest_terminal() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let task_path = tasks_dir.join("T01.json");
    fs::write(&task_path, "{}").unwrap();

    // 1. Manifest says COMPLETED
    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "COMPLETED" }]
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

    // 2. Pulse says IN_PROGRESS (e.g. some manual intervention or testing)
    let pulse_dir = root.join("forge/_runtime/tasks/S0001-B001-T01");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join("pulse.json"),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    // 3. get_task_status SHOULD return IN_PROGRESS because Pulse > Manifest
    // CURRENTLY it returns COMPLETED because Manifest terminal status wins.
    let status = get_task_status(&task_path, "S0001-B001-T01");
    assert_eq!(
        status,
        TaskStatus::InProgress,
        "Pulse status should win over Manifest COMPLETED"
    );
}

#[test]
fn test_transition_task_multi_write_to_manifest() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let tasks_dir = root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let task_path = tasks_dir.join("T01.json");

    let task = crate::registry::task::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        title: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let task_json = serde_json::json!({
        "id": task.id,
        "blueprint": task.blueprint,
        "specification": task.specification,
        "title": task.title,
        "status": "READY"
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "READY" }]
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

    // Transition READY -> IN_PROGRESS
    transition_task(
        &task_path,
        TaskStatus::Ready,
        TaskStatus::InProgress,
        Some(crate::pure::task_machine::AgentRole::Foreman),
        Some("S0001-B001-T01"),
        None,
    )
    .unwrap();

    // Verify manifest was updated
    let manifest: Manifest = read_registry(&manifest_path).unwrap();
    let task_entry = &manifest.specifications[0].blueprints[0].tasks[0];
    assert_eq!(
        task_entry.status,
        TaskStatus::InProgress,
        "transition_task should update manifest.json"
    );
}

#[test]
fn test_manifest_removes_derived_status_from_disk() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    // Initialize git repo to prevent leaking up to real project root
    std::process::Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .unwrap();

    let manifest_path = root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    // Create manifest JSON with "status" fields for spec and blueprint (which should be removed)
    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [
            {
                "id": "S0001",
                "title": "S1",
                "status": "APPROVED",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "status": "READY",
                        "tasks": [{ "id": "T01", "title": "T1", "status": "COMPLETED" }]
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

    // Call read_manifest (it populates computed_status)
    let manifest = crate::registry::manifest::read_manifest(&manifest_path).unwrap();
    assert_eq!(
        manifest.specifications[0].computed_status,
        crate::pure::task_machine::SpecificationStatus::Verified
    );

    // Call write_manifest (it should NOT write status for spec/blueprint)
    crate::registry::manifest::write_manifest(&manifest_path, &manifest).unwrap();

    // Read back as raw JSON to verify fields are gone
    let raw_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    let spec = &raw_json["specifications"][0];
    assert!(
        spec.get("status").is_none(),
        "Specification status should be removed from disk"
    );
    let bp = &spec["blueprints"][0];
    assert!(
        bp.get("status").is_none(),
        "Blueprint status should be removed from disk"
    );

    // Task status SHOULD remain
    assert_eq!(bp["tasks"][0]["status"], "COMPLETED");
}
