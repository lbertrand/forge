use super::*;
use crate::pure::task_machine::{BlueprintStatus, SpecificationStatus, TaskStatus};
use std::collections::HashMap;
use tempfile::tempdir;

#[test]
fn test_specification_compute_status_exhaustive() {
    let mut spec = SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![],
        ..Default::default()
    };

    // Empty blueprints, default to Draft if no status set
    assert_eq!(spec.compute_status(), SpecificationStatus::Draft);

    // Explicit status (Proposed, Approved)
    spec.status = Some(SpecificationStatus::Proposed);
    assert_eq!(spec.compute_status(), SpecificationStatus::Proposed);

    spec.status = Some(SpecificationStatus::Approved);
    assert_eq!(spec.compute_status(), SpecificationStatus::Approved);

    // BLUEPRINT STATUSES
    let statuses = vec![
        BlueprintStatus::Draft,
        BlueprintStatus::Proposed,
        BlueprintStatus::Approved,
        BlueprintStatus::Implementation,
        BlueprintStatus::Verified,
        BlueprintStatus::Deprecated,
    ];

    for status in statuses {
        spec.blueprints = vec![BlueprintEntry {
            id: "B1".to_string(),
            status: Some(status),
            ..Default::default()
        }];
        let expected = match status {
            BlueprintStatus::Draft => SpecificationStatus::Draft,
            BlueprintStatus::Proposed => SpecificationStatus::Proposed,
            BlueprintStatus::Approved => SpecificationStatus::Approved,
            BlueprintStatus::Implementation => SpecificationStatus::Implementation,
            BlueprintStatus::Verified => SpecificationStatus::Verified,
            BlueprintStatus::Deprecated => SpecificationStatus::Deprecated,
        };
        assert_eq!(spec.compute_status(), expected);
    }

    // Multiple blueprints, min rank (Draft wins)
    spec.blueprints = vec![
        BlueprintEntry {
            id: "B1".to_string(),
            status: Some(BlueprintStatus::Verified),
            ..Default::default()
        },
        BlueprintEntry {
            id: "B2".to_string(),
            status: Some(BlueprintStatus::Draft),
            ..Default::default()
        },
    ];
    assert_eq!(spec.compute_status(), SpecificationStatus::Draft);

    // Test rank comparison equality (verified <= verified)
    spec.blueprints = vec![
        BlueprintEntry {
            id: "B1".to_string(),
            status: Some(BlueprintStatus::Verified),
            ..Default::default()
        },
        BlueprintEntry {
            id: "B2".to_string(),
            status: Some(BlueprintStatus::Verified),
            ..Default::default()
        },
    ];
    assert_eq!(spec.compute_status(), SpecificationStatus::Verified);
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
fn test_task_pulse_patch_exhaustive_dedup_and_partial_matches() {
    let mut p1 = TaskPulse::default();

    // Checkpoints deduplication with partial matches
    p1.checkpoints = vec![Checkpoint {
        phase: "PHASE_1".to_string(),
        description: "DESC_1".to_string(),
        data: Some(serde_json::json!({"val": 1})),
        ..Default::default()
    }];

    let p2 = TaskPulse {
        checkpoints: vec![
            // Exact match (ignored)
            Checkpoint {
                phase: "PHASE_1".to_string(),
                description: "DESC_1".to_string(),
                data: Some(serde_json::json!({"val": 1})),
                ..Default::default()
            },
            // Phase match, description mismatch (added)
            Checkpoint {
                phase: "PHASE_1".to_string(),
                description: "DESC_2".to_string(),
                ..Default::default()
            },
            // Phase match, description match, data mismatch (added)
            Checkpoint {
                phase: "PHASE_1".to_string(),
                description: "DESC_1".to_string(),
                data: Some(serde_json::json!({"val": 2})),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    p1.patch(p2);
    assert_eq!(p1.checkpoints.len(), 3);

    // Memory deduplication with partial matches
    p1.memory = vec![Lesson {
        agent: "SMITH".to_string(),
        insight: "INSIGHT_1".to_string(),
        category: "CAT_1".to_string(),
        ..Default::default()
    }];
    let p3 = TaskPulse {
        memory: vec![
            // Exact match
            Lesson {
                agent: "SMITH".to_string(),
                insight: "INSIGHT_1".to_string(),
                category: "CAT_1".to_string(),
                ..Default::default()
            },
            // Agent match, insight mismatch
            Lesson {
                agent: "SMITH".to_string(),
                insight: "INSIGHT_2".to_string(),
                category: "CAT_1".to_string(),
                ..Default::default()
            },
            // Agent match, insight match, category mismatch
            Lesson {
                agent: "SMITH".to_string(),
                insight: "INSIGHT_1".to_string(),
                category: "CAT_2".to_string(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    p1.patch(p3);
    assert_eq!(p1.memory.len(), 3);

    // Findings deduplication with partial matches
    p1.findings = vec![Finding {
        agent: "INSPECTOR".to_string(),
        verdict: "PASS".to_string(),
        details: "DET_1".to_string(),
        data: Some(serde_json::json!({"val": 1})),
        ..Default::default()
    }];
    let p4 = TaskPulse {
        findings: vec![
            // Exact
            Finding {
                agent: "INSPECTOR".to_string(),
                verdict: "PASS".to_string(),
                details: "DET_1".to_string(),
                data: Some(serde_json::json!({"val": 1})),
                ..Default::default()
            },
            // Agent match, verdict mismatch
            Finding {
                agent: "INSPECTOR".to_string(),
                verdict: "FAIL".to_string(),
                details: "DET_1".to_string(),
                ..Default::default()
            },
            // Agent match, verdict match, details mismatch
            Finding {
                agent: "INSPECTOR".to_string(),
                verdict: "PASS".to_string(),
                details: "DET_2".to_string(),
                ..Default::default()
            },
            // Agent match, verdict match, details match, data mismatch
            Finding {
                agent: "INSPECTOR".to_string(),
                verdict: "PASS".to_string(),
                details: "DET_1".to_string(),
                data: Some(serde_json::json!({"val": 2})),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    p1.patch(p4);
    assert_eq!(p1.findings.len(), 4);
}

#[test]
fn test_task_pulse_delete_exhaustive() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let global_id = "S1-B1-T1";
    let pulse_dir = root.join("forge/.runtime/pulses");
    std::fs::create_dir_all(&pulse_dir).unwrap();
    let path = pulse_dir.join(format!("{}.json", global_id));
    std::fs::write(&path, "{}").unwrap();

    assert!(path.exists());
    TaskPulse::delete(root, global_id).unwrap();
    assert!(!path.exists());

    // Delete non-existent should not fail (covers path.exists() == false)
    TaskPulse::delete(root, "MISSING").unwrap();
}

#[test]
fn test_patch_task_promotion_trigger() {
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

    // 1. Status change -> should trigger promotion
    let mut patch = HashMap::new();
    patch.insert("status".to_string(), serde_json::json!("IN_PROGRESS"));
    patch_task(&path, patch, Some("S1-B1-T1")).unwrap();

    let updated = read_task(&path).unwrap();
    assert_eq!(updated.status, TaskStatus::InProgress);

    // 2. Status SAME -> should NOT trigger promotion (coverage of branch)
    let mut patch2 = HashMap::new();
    patch2.insert("status".to_string(), serde_json::json!("IN_PROGRESS"));
    patch_task(&path, patch2, Some("S1-B1-T1")).unwrap();

    // 3. No status in patch -> should NOT trigger promotion (coverage of branch)
    let mut patch3 = HashMap::new();
    patch3.insert("title".to_string(), serde_json::json!("New Title"));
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

#[test]
fn test_task_pulse_patch_exhaustive_more() {
    let mut p1 = TaskPulse {
        checkpoints: vec![Checkpoint {
            phase: "A".to_string(),
            description: "D1".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            agent: "S1".to_string(),
            insight: "I1".to_string(),
            category: "C1".to_string(),
            ..Default::default()
        }],
        findings: vec![Finding {
            agent: "I1".to_string(),
            verdict: "P".to_string(),
            details: "D1".to_string(),
            ..Default::default()
        }],
        review: None,
        ..Default::default()
    };

    let p2 = TaskPulse {
        checkpoints: vec![Checkpoint {
            phase: "A".to_string(),
            description: "D1".to_string(),
            ..Default::default()
        }],
        memory: vec![Lesson {
            agent: "S1".to_string(),
            insight: "I1".to_string(),
            category: "C1".to_string(),
            ..Default::default()
        }],
        findings: vec![Finding {
            agent: "I1".to_string(),
            verdict: "P".to_string(),
            details: "D1".to_string(),
            ..Default::default()
        }],
        review: Some(ReviewPackage {
            verdict: "P2".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };

    // Test merging duplicates
    p1.patch(p2);
    assert_eq!(p1.checkpoints.len(), 1);
    assert_eq!(p1.memory.len(), 1);
    assert_eq!(p1.findings.len(), 1);
    assert_eq!(p1.review.as_ref().unwrap().verdict, "P2");

    // Test internal deduplication (drain)
    p1.checkpoints.push(Checkpoint {
        phase: "A".to_string(),
        description: "D1".to_string(),
        ..Default::default()
    });
    p1.memory.push(Lesson {
        agent: "S1".to_string(),
        insight: "I1".to_string(),
        category: "C1".to_string(),
        ..Default::default()
    });
    p1.findings.push(Finding {
        agent: "I1".to_string(),
        verdict: "P".to_string(),
        details: "D1".to_string(),
        ..Default::default()
    });

    // Merge with empty to trigger internal deduplication
    p1.patch(TaskPulse::default());
    assert_eq!(p1.checkpoints.len(), 1);
    assert_eq!(p1.memory.len(), 1);
    assert_eq!(p1.findings.len(), 1);
}
