use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus};
use crate::registry::manifest::{
    BlueprintEntry, Manifest, SpecificationEntry, TaskEntry, read_manifest,
};
use crate::registry::pulse::{PulseContext, TaskPulse};
use std::fs;
use tempfile::tempdir;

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
    let pulse_dir = project_root.join("forge/.runtime/tasks/S0012-B001-T01");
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
    let pulse_dir = project_root.join("forge/.runtime/tasks/S0012-B001-T10");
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
