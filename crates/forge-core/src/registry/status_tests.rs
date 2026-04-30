use crate::pure::task_machine::{BlueprintStatus, TaskStatus};
use crate::registry::manifest::read_manifest;
use crate::registry::pulse::{PulseContext, TaskPulse};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_get_task_status_pulse_primacy() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();

    // Create forge registry structure
    let tasks_dir = project_root.join("forge/registry/specifications/S0012/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    let task_path = tasks_dir.join("T01.json");
    let task_json = serde_json::json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0012",
        "title": "Test Task",
        "status": "PENDING"
    });
    fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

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
fn test_manifest_computed_blueprint_status() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();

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

    let t01_json = serde_json::json!({
        "id": "T01",
        "blueprint": "B001",
        "specification": "S0012",
        "title": "Task 1",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    let t02_json = serde_json::json!({
        "id": "T02",
        "blueprint": "B001",
        "specification": "S0012",
        "title": "Task 2",
        "depends_on": [],
        "blocks": [],
        "ears_requirements": []
    });
    fs::write(
        tasks_dir.join("T01.json"),
        serde_json::to_string(&t01_json).unwrap(),
    )
    .unwrap();
    fs::write(
        tasks_dir.join("T02.json"),
        serde_json::to_string(&t02_json).unwrap(),
    )
    .unwrap();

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

    // Patching config should succeed
    let patch3 = serde_json::json!([
        { "op": "replace", "path": "/config/modularity/max_file_lines", "value": 600 }
    ]);
    let res3 = crate::registry::manifest::patch_manifest(&manifest_path, patch3);
    assert!(res3.is_ok());

    // Test read_manifest failure
    let bad_path = temp.path().join("non_existent.json");
    let res_bad = crate::registry::manifest::read_manifest(&bad_path);
    assert!(res_bad.is_err());

    // Patching with object (invalid key)
    let patch4 = serde_json::json!({
        "project": "Fail"
    });
    let res4 = crate::registry::manifest::patch_manifest(&manifest_path, patch4);
    assert!(res4.is_err());
    assert!(res4.unwrap_err().to_string().contains("ACCESS_DENIED"));

    // Patching with object (targeting specifications)
    let patch5 = serde_json::json!({
        "specifications": []
    });
    let res5 = crate::registry::manifest::patch_manifest(&manifest_path, patch5);
    assert!(res5.is_err());
    assert!(res5.unwrap_err().to_string().contains("RESTRICTED_PATH"));
}

#[test]
fn test_read_manifest_multiple_specs_computed_status() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();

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
                        "tasks": [{ "id": "T01", "title": "Task 1", "status": "COMPLETED" }]
                    }
                ]
            },
            {
                "id": "S0002",
                "title": "Spec 2",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "BP 2",
                        "tasks": [{ "id": "T01", "title": "Task 1", "status": "PENDING" }]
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

    // S0001-B001-T01 (No status in file)
    let s1_t01_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    fs::create_dir_all(&s1_t01_dir).unwrap();
    let s1_t01_json = serde_json::json!({
        "id": "T01", "blueprint": "B001", "specification": "S0001", "title": "T1",
        "depends_on": [], "blocks": [], "ears_requirements": []
    });
    fs::write(
        s1_t01_dir.join("T01.json"),
        serde_json::to_string(&s1_t01_json).unwrap(),
    )
    .unwrap();

    // S0002-B001-T01 (No status in file)
    let s2_t01_dir = project_root.join("forge/registry/specifications/S0002/blueprints/B001/tasks");
    fs::create_dir_all(&s2_t01_dir).unwrap();
    let s2_t01_json = serde_json::json!({
        "id": "T01", "blueprint": "B001", "specification": "S0002", "title": "T1",
        "depends_on": [], "blocks": [], "ears_requirements": []
    });
    fs::write(
        s2_t01_dir.join("T01.json"),
        serde_json::to_string(&s2_t01_json).unwrap(),
    )
    .unwrap();

    let manifest = read_manifest(&manifest_path).unwrap();

    assert_eq!(manifest.specifications[0].id, "S0001");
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

    // Task file has NO status (or Pending)
    let tasks_dir = project_root.join("forge/registry/specifications/S0012/blueprints/B001/tasks");
    fs::create_dir_all(&tasks_dir).unwrap();
    let t10_json = serde_json::json!({
        "id": "T10", "blueprint": "B001", "specification": "S0012", "title": "Task 10",
        "depends_on": [], "blocks": [], "ears_requirements": []
    });
    fs::write(
        tasks_dir.join("T10.json"),
        serde_json::to_string(&t10_json).unwrap(),
    )
    .unwrap();

    // 1. get_task_status SHOULD see READY from manifest
    let status =
        crate::registry::task::get_task_status(&tasks_dir.join("T10.json"), "S0012-B001-T10");
    assert_eq!(status, TaskStatus::Ready);

    // 2. read_task SHOULD also see READY
    let task = crate::registry::task::read_task(&tasks_dir.join("T10.json")).unwrap();
    assert_eq!(
        task.status,
        TaskStatus::Ready,
        "read_task failed to pick up READY status from manifest"
    );
}

#[test]
fn test_ready_task_sorting_priority() {
    let temp = tempdir().unwrap();
    let project_root = temp.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();

    let manifest_json = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "production_schedule": ["S0012", "S0008"],
        "specifications": [
            {
                "id": "S0012",
                "title": "S12",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "tasks": [{ "id": "T10", "title": "T10", "status": "READY" }]
                    }
                ]
            },
            {
                "id": "S0008",
                "title": "S08",
                "blueprints": [
                    {
                        "id": "B001",
                        "title": "B1",
                        "tasks": [{ "id": "T01", "title": "T01", "status": "READY" }]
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

    // Create task files
    let s12_dir = project_root.join("forge/registry/specifications/S0012/blueprints/B001/tasks");
    fs::create_dir_all(&s12_dir).unwrap();
    let s12_t10_json = serde_json::json!({
        "id": "T10", "blueprint": "B001", "specification": "S0012", "title": "T10",
        "depends_on": [], "blocks": [], "ears_requirements": []
    });
    fs::write(
        s12_dir.join("T10.json"),
        serde_json::to_string(&s12_t10_json).unwrap(),
    )
    .unwrap();

    let s08_dir = project_root.join("forge/registry/specifications/S0008/blueprints/B001/tasks");
    fs::create_dir_all(&s08_dir).unwrap();
    let s08_t01_json = serde_json::json!({
        "id": "T01", "blueprint": "B001", "specification": "S0008", "title": "T01",
        "depends_on": [], "blocks": [], "ears_requirements": []
    });
    fs::write(
        s08_dir.join("T01.json"),
        serde_json::to_string(&s08_t01_json).unwrap(),
    )
    .unwrap();

    // Load tasks using read_task
    let t10 = crate::registry::read_task(&s12_dir.join("T10.json")).unwrap();
    let t01 = crate::registry::read_task(&s08_dir.join("T01.json")).unwrap();

    let mut task_map = std::collections::HashMap::new();
    task_map.insert("S0012-B001-T10".to_string(), t10);
    task_map.insert("S0008-B001-T01".to_string(), t01);

    let ready_ids = vec!["S0008-B001-T01".to_string(), "S0012-B001-T10".to_string()];
    let manifest = crate::registry::read_manifest(&manifest_path).unwrap();

    let sorted =
        crate::pure::graph_solver::DependencyResolver::sort_tasks_for_execution_with_schedule(
            &ready_ids,
            &task_map,
            &manifest.production_schedule,
        );

    assert_eq!(sorted[0], "S0012-B001-T10");
}
