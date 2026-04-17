use super::*;
use crate::pure::task_machine::{SpecificationStatus, TaskStatus};
use crate::registry::manifest::TaskEntry;
use tempfile::tempdir;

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
    spec.blueprints = vec![
        BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                computed_status: TaskStatus::Deprecated,
                ..Default::default()
            }],
            ..Default::default()
        }
    ];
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
fn test_task_pulse_patch_exhaustive_dedup_removed() {
    // This test was removed because the fields (checkpoints, memory, findings)
    // were removed from TaskPulse struct during schema refactor.
}

#[test]
fn test_task_pulse_delete_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let global_id = "S1-B1-T1";
    let pulse_dir = root.join("forge/.runtime/tasks").join(global_id);
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let path = pulse_dir.join("pulse.json");
    std::fs::write(&path, "{}").unwrap();

    assert!(path.exists());
    TaskPulse::delete(root, global_id).unwrap();
    assert!(!path.exists());
}

#[test]
fn test_patch_task_status_locked() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let tasks_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();
    let path = tasks_dir.join("T1.json");

    let t1 = Task {
        id: "T1".to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };
    std::fs::write(&path, serde_json::to_string(&t1).unwrap()).unwrap();

    // 1. Status change -> should FAIL with STATUS_FIELD_LOCKED
    let patch = serde_json::json!({ "status": "IN_PROGRESS" });
    let res = patch_task(&path, patch, Some("S1-B1-T1"));
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("STATUS_FIELD_LOCKED"));

    // 2. RFC 6902 status change -> should FAIL with STATUS_FIELD_LOCKED
    let patch2 = serde_json::json!([
        { "op": "replace", "path": "/status", "value": "IN_PROGRESS" }
    ]);
    let res2 = patch_task(&path, patch2, Some("S1-B1-T1"));
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("STATUS_FIELD_LOCKED"));

    // 3. Non-status field -> should succeed
    let patch3 = serde_json::json!({ "title": "New Title" });
    patch_task(&path, patch3, Some("S1-B1-T1")).unwrap();
}

#[test]
fn test_specification_io_errors_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let reg_dir = root.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();

    // Test Case 1: Manifest exists, spec NOT in manifest
    let manifest = Manifest {
        specifications: vec![],
        ..Default::default()
    };
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = crate::registry::specification::read_specification(root, "S1");
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("not found in manifest")
    );

    // Test Case 2: Spec IN manifest, but file missing
    let manifest2 = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S2".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest2).unwrap(),
    )
    .unwrap();

    let res2 = crate::registry::specification::read_specification(root, "S2");
    assert!(res2.is_err());
    assert!(res2.unwrap_err().to_string().contains("not found at"));

    // Test Case 3: Spec IN manifest, file exists but UNREADABLE
    let spec_dir = reg_dir.join("specifications/S2");
    std::fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "content").unwrap();

    // Make file unreadable (permission denied)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&spec_path).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&spec_path, perms).unwrap();

        let res3 = crate::registry::specification::read_specification(root, "S2");
        assert!(res3.is_err());
        assert!(
            res3.unwrap_err()
                .to_string()
                .contains("Error reading spec file")
        );

        // Cleanup permissions so tempdir can be removed
        let mut perms = std::fs::metadata(&spec_path).unwrap().permissions();
        perms.set_mode(0o644);
        std::fs::set_permissions(&spec_path, perms).unwrap();
    }

    // Test Case 4: Write failure
    let unreadable_dir = root.join("readonly");
    std::fs::create_dir_all(&unreadable_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&unreadable_dir).unwrap().permissions();
        perms.set_mode(0o555); // Read and execute only
        std::fs::set_permissions(&unreadable_dir, perms).unwrap();

        let res4 =
            crate::registry::specification::write_specification(&unreadable_dir, "S1", "content");
        assert!(res4.is_err());
        // create_dir_all might fail first, or write might fail

        // Cleanup
        let mut perms = std::fs::metadata(&unreadable_dir).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&unreadable_dir, perms).unwrap();
    }
}

#[test]
fn test_blueprint_io_errors_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let reg_dir = root.join("forge/registry");
    std::fs::create_dir_all(&reg_dir).unwrap();

    let manifest = Manifest {
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    std::fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    // File missing case
    let res = crate::registry::blueprint::read_blueprint(root, "S1", "B1");
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Error reading blueprint doc")
    );

    // Write failure
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let readonly_root = temp.path().join("readonly_bp");
        std::fs::create_dir_all(&readonly_root).unwrap();
        let mut perms = std::fs::metadata(&readonly_root).unwrap().permissions();
        perms.set_mode(0o555);
        std::fs::set_permissions(&readonly_root, perms).unwrap();

        let res2 =
            crate::registry::blueprint::write_blueprint(&readonly_root, "S1", "B1", "content");
        assert!(res2.is_err());

        let mut perms = std::fs::metadata(&readonly_root).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&readonly_root, perms).unwrap();
    }
}

#[test]
fn test_blueprint_data_skips_non_json_and_dirs() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let tasks_dir = root.join("forge/registry/specifications/S1/blueprints/B1/tasks");
    std::fs::create_dir_all(&tasks_dir).unwrap();

    // Valid json task
    std::fs::write(tasks_dir.join("T1.json"), "{}").unwrap();
    // Non-json task
    std::fs::write(tasks_dir.join("T2.txt"), "{}").unwrap();
    // No extension
    std::fs::write(tasks_dir.join("T3"), "{}").unwrap();
    // A directory
    std::fs::create_dir(tasks_dir.join("T4.json")).unwrap();

    let bp = get_blueprint_data(root, "S1", "B1").unwrap();
    assert_eq!(bp.tasks.len(), 1);
    assert_eq!(bp.tasks[0], "T1");
}
