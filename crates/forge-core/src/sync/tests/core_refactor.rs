use crate::registry::{
    BlueprintEntry, Manifest, SpecificationEntry, Task, manifest::TaskEntry, write_manifest,
};
use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncReport, SyncTool};
use anyhow::Result;
use std::fs;

#[test]
fn test_sync_corrupted_task_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Task 1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let tasks_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&tasks_dir)?;

    // Write a corrupted JSON file
    std::fs::write(tasks_dir.join("T01.json"), "{ invalid json }")?;

    // Also write specification.md and blueprint.md to avoid MISSING_FILE warnings for them
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S0001",
    )?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
        "# B001",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    let has_corrupted = report
        .inconsistencies
        .iter()
        .any(|inc| matches!(inc, Inconsistency::CorruptedTask { .. }));
    assert!(has_corrupted, "Should report CorruptedTask inconsistency");

    Ok(())
}

#[test]
fn test_sync_corrupted_specification_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let spec_dir = project_root.join("forge/registry/specifications/S0001");
    std::fs::create_dir_all(&spec_dir)?;

    // Create a directory where specification.md should be
    std::fs::create_dir(spec_dir.join("specification.md"))?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    let has_corrupted = report
        .inconsistencies
        .iter()
        .any(|inc| matches!(inc, Inconsistency::CorruptedSpecification { .. }));
    assert!(
        has_corrupted,
        "Should report CorruptedSpecification inconsistency"
    );

    Ok(())
}

#[test]
fn test_sync_task_id_collision_across_blueprints() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![
                BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![
                        TaskEntry {
                            id: "T01".to_string(),
                            title: "Task 1 in B1".to_string(),
                            ..Default::default()
                        },
                        TaskEntry {
                            id: "T02".to_string(),
                            title: "Task 2 in B1 depending on B2/T01".to_string(),
                            depends_on: vec!["S0001-B002-T01".to_string()],
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
                BlueprintEntry {
                    id: "B002".to_string(),
                    title: "B2".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(), // SAME ID
                        title: "Task 1 in B2".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Write task files
    for (bp, tasks) in &[
        (
            "B001",
            vec![("T01", vec![]), ("T02", vec!["S0001-B002-T01"])],
        ),
        ("B002", vec![("T01", vec![])]),
    ] {
        let tasks_dir = project_root.join(format!(
            "forge/registry/specifications/S0001/blueprints/{}/tasks",
            bp
        ));
        std::fs::create_dir_all(&tasks_dir)?;

        for (task_id, deps) in tasks {
            let task = Task {
                id: task_id.to_string(),
                blueprint: bp.to_string(),
                specification: "S0001".to_string(),
                depends_on: deps.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            };
            // Use direct fs::write to bypass write_task's local-only validation
            std::fs::write(
                tasks_dir.join(format!("{}.json", task_id)),
                serde_json::to_string(&task)?,
            )?;
        }

        // Design docs
        std::fs::write(
            project_root.join(format!(
                "forge/registry/specifications/S0001/blueprints/{}/blueprint.md",
                bp
            )),
            format!("# {}", bp),
        )?;
    }
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S0001",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    // There should be no dangling dependencies if collision is handled correctly
    let dangling = report
        .inconsistencies
        .iter()
        .find(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
    assert!(
        dangling.is_none(),
        "Should not report dangling dependency for valid cross-blueprint reference: {:?}",
        dangling
    );

    Ok(())
}

#[test]
fn test_sync_local_task_id_dependency() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![
                    TaskEntry {
                        id: "T01".to_string(),
                        title: "Task 1".to_string(),
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T02".to_string(),
                        title: "Task 2 depending on T01".to_string(),
                        depends_on: vec!["T01".to_string()],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let tasks_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&tasks_dir)?;

    for (task_id, deps) in &[("T01", vec![]), ("T02", vec!["T01"])] {
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            depends_on: deps.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join(format!("{}.json", task_id)),
            serde_json::to_string(&task)?,
        )?;
    }

    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S1",
    )?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
        "# B1",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    let dangling = report
        .inconsistencies
        .iter()
        .find(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
    assert!(
        dangling.is_none(),
        "Should correctly resolve local task ID dependency"
    );

    Ok(())
}

#[test]
fn test_sync_corrupted_blueprint_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let bp_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001");
    std::fs::create_dir_all(&bp_dir)?;

    // Create a directory where blueprint.md should be to trigger an error
    std::fs::create_dir(bp_dir.join("blueprint.md"))?;

    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S1",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    let has_corrupted = report
        .inconsistencies
        .iter()
        .any(|inc| matches!(inc, Inconsistency::CorruptedBlueprint { .. }));
    assert!(
        has_corrupted,
        "Should report CorruptedBlueprint inconsistency"
    );

    Ok(())
}

#[test]
fn test_sync_global_ids() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![
                BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        title: "Task 1".to_string(),
                        depends_on: vec!["S0001-B002-T02".to_string()],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                BlueprintEntry {
                    id: "B002".to_string(),
                    title: "B2".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T02".to_string(),
                        title: "Task 2".to_string(),
                        blocks: vec!["S0001-B001-T01".to_string()],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Write task files
    for (bp, task_id, deps, blocks) in &[
        ("B001", "T01", vec!["S0001-B002-T02"], vec![]),
        ("B002", "T02", vec![], vec!["S0001-B001-T01"]),
    ] {
        let tasks_dir = project_root.join(format!(
            "forge/registry/specifications/S0001/blueprints/{}/tasks",
            bp
        ));
        std::fs::create_dir_all(&tasks_dir)?;

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp.to_string(),
            specification: "S0001".to_string(),
            depends_on: deps.iter().map(|s| s.to_string()).collect(),
            blocks: blocks.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join(format!("{}.json", task_id)),
            serde_json::to_string(&task)?,
        )?;

        std::fs::write(
            project_root.join(format!(
                "forge/registry/specifications/S0001/blueprints/{}/blueprint.md",
                bp
            )),
            format!("# {}", bp),
        )?;
    }

    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S1",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(
        report.is_empty(),
        "Should resolve global IDs: {:?}",
        report.inconsistencies
    );

    Ok(())
}

#[test]
fn test_sync_new_no_root() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let sync_tool = SyncTool::new(temp.path());
    assert_eq!(sync_tool.project_root, temp.path());
    Ok(())
}

#[test]
fn test_sync_cross_blueprint_search() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![
                BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        title: "Task 1".to_string(),
                        depends_on: vec!["T02".to_string()], // Short ID
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                BlueprintEntry {
                    id: "B002".to_string(),
                    title: "B2".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T02".to_string(),
                        title: "Task 2".to_string(),
                        blocks: vec!["T01".to_string()], // Short ID
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Write task files
    for (bp, task_id, deps, blocks) in &[
        ("B001", "T01", vec!["T02"], vec![]),
        ("B002", "T02", vec![], vec!["T01"]),
    ] {
        let tasks_dir = project_root.join(format!(
            "forge/registry/specifications/S0001/blueprints/{}/tasks",
            bp
        ));
        std::fs::create_dir_all(&tasks_dir)?;

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp.to_string(),
            specification: "S0001".to_string(),
            depends_on: deps.iter().map(|s| s.to_string()).collect(),
            blocks: blocks.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join(format!("{}.json", task_id)),
            serde_json::to_string(&task)?,
        )?;

        std::fs::write(
            project_root.join(format!(
                "forge/registry/specifications/S0001/blueprints/{}/blueprint.md",
                bp
            )),
            format!("# {}", bp),
        )?;
    }

    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S1",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(
        report.is_empty(),
        "Should resolve cross-blueprint short IDs: {:?}",
        report.inconsistencies
    );

    Ok(())
}

#[test]
fn test_sync_cross_blueprint_short_id_hit_break() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![
                BlueprintEntry {
                    id: "B001".to_string(),
                    title: "B1".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T01".to_string(),
                        title: "Task 1".to_string(),
                        depends_on: vec!["T02".to_string()], // Short ID in B002
                        blocks: vec!["T02".to_string()],     // Short ID in B002
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                BlueprintEntry {
                    id: "B002".to_string(),
                    title: "B2".to_string(),
                    tasks: vec![TaskEntry {
                        id: "T02".to_string(),
                        title: "Task 2".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Write task files
    for (bp, task_id, deps, blocks) in &[
        ("B001", "T01", vec!["T02"], vec!["T02"]),
        ("B002", "T02", vec![], vec![]),
    ] {
        let tasks_dir = project_root.join(format!(
            "forge/registry/specifications/S0001/blueprints/{}/tasks",
            bp
        ));
        std::fs::create_dir_all(&tasks_dir)?;

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp.to_string(),
            specification: "S0001".to_string(),
            depends_on: deps.iter().map(|s| s.to_string()).collect(),
            blocks: blocks.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join(format!("{}.json", task_id)),
            serde_json::to_string(&task)?,
        )?;

        std::fs::write(
            project_root.join(format!(
                "forge/registry/specifications/S0001/blueprints/{}/blueprint.md",
                bp
            )),
            format!("# {}", bp),
        )?;
    }

    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S1",
    )?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(
        report.is_empty(),
        "Should resolve cross-blueprint short IDs and hit break points: {:?}",
        report.inconsistencies
    );

    Ok(())
}

#[test]
fn test_sync_unparsable_task_validation() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Task 1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let bp_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001");
    std::fs::create_dir_all(bp_dir.join("tasks"))?;
    std::fs::write(bp_dir.join("blueprint.md"), "# B1")?;
    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S1",
    )?;

    // Create a task file that is VALID JSON but will fail VALIDATION
    // (e.g. by making it a directory when validator tries to read it again? No, that's for corrupted task)
    // Actually, SpecificationValidator::validate_task calls find_line_number which reads the file.
    // If we make the task file unreadable AFTER it was read by read_task...
    // Wait, the new sync_blueprint calls validate_task which also uses std::fs::read_to_string.

    let task_path = bp_dir.join("tasks/T01.json");
    let task = Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        ..Default::default()
    };
    std::fs::write(&task_path, serde_json::to_string(&task)?)?;

    // Now make it a directory to trigger Err in validate_task
    std::fs::remove_file(&task_path)?;
    std::fs::create_dir(&task_path)?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(!report.is_empty());
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|inc| matches!(inc, Inconsistency::CorruptedTask { .. }))
    );

    Ok(())
}

#[test]
fn test_sync_exhaustive_display() -> Result<()> {
    let inconsistencies = vec![
        Inconsistency::MissingVision,
        Inconsistency::MissingSpecification {
            specification_id: "S0001".to_string(),
        },
        Inconsistency::CorruptedSpecification {
            specification_id: "S0001".to_string(),
            error: "err".to_string(),
        },
        Inconsistency::MissingBlueprint {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
        },
        Inconsistency::CorruptedBlueprint {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            error: "err".to_string(),
        },
        Inconsistency::MissingTask {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
        },
        Inconsistency::CorruptedTask {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
            error: "err".to_string(),
        },
        Inconsistency::CorruptedVision {
            error: "err".to_string(),
        },
        Inconsistency::CorruptedManifest {
            error: "err".to_string(),
        },
        Inconsistency::UntrackedTask {
            specification_id: "S0001".to_string(),
            blueprint_id: "B001".to_string(),
            task_id: "T01".to_string(),
        },
        Inconsistency::DanglingDependency {
            task_id: "T01".to_string(),
            dep_id: "D01".to_string(),
        },
        Inconsistency::SelfReference {
            task_id: "T01".to_string(),
        },
        Inconsistency::DanglingBlock {
            task_id: "T01".to_string(),
            blocked_id: "B02".to_string(),
        },
    ];

    for inc in &inconsistencies {
        let s = format!("{}", inc);
        assert!(!s.is_empty());
    }

    let report = SyncReport {
        inconsistencies,
        ears_warnings: vec!["EARS warning".to_string()],
    };

    let s = format!("{}", report);
    assert!(s.contains("Initiating Facility Synchronization Audit..."));
    assert!(s.contains("⚠ MISSING_FILE"));
    assert!(s.contains("EARS Syntax Compliance Report:"));
    assert!(s.contains("Audit failed with 13 inconsistencies found."));

    let empty_report = SyncReport::default();
    let s_empty = format!("{}", empty_report);
    assert!(s_empty.contains("✔ Registry consistency audit PASSED."));

    Ok(())
}

#[test]
fn test_sync_untracked_and_referential_inconsistencies() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Task 1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let spec_dir = project_root.join("forge/registry/specifications/S0001");
    let bp_dir = spec_dir.join("blueprints/B001");
    let tasks_dir = bp_dir.join("tasks");
    std::fs::create_dir_all(&tasks_dir)?;

    // 1. Valid Task T01 but with Self-Reference and Dangling Dependency/Block
    let t01 = Task {
        id: "T01".to_string(),
        specification: "S0001".to_string(),
        blueprint: "B001".to_string(),
        depends_on: vec!["NON_EXISTENT".to_string()],
        blocks: vec!["T01".to_string(), "ALSO_NON_EXISTENT".to_string()],
        ..Default::default()
    };
    std::fs::write(tasks_dir.join("T01.json"), serde_json::to_string(&t01)?)?;

    // 2. Untracked Task T02 (on disk but not in manifest)
    let t02 = Task {
        id: "T02".to_string(),
        specification: "S0001".to_string(),
        blueprint: "B001".to_string(),
        ..Default::default()
    };
    std::fs::write(tasks_dir.join("T02.json"), serde_json::to_string(&t02)?)?;

    // Design docs
    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;
    std::fs::write(spec_dir.join("specification.md"), "# Spec 1")?;
    std::fs::write(bp_dir.join("blueprint.md"), "# B1")?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(
        report
            .inconsistencies
            .iter()
            .any(|inc| matches!(inc, Inconsistency::UntrackedTask { .. })),
        "Should report UntrackedTask"
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|inc| matches!(inc, Inconsistency::DanglingDependency { .. })),
        "Should report DanglingDependency"
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|inc| matches!(inc, Inconsistency::SelfReference { .. })),
        "Should report SelfReference"
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|inc| matches!(inc, Inconsistency::DanglingBlock { .. })),
        "Should report DanglingBlock"
    );

    Ok(())
}

#[test]
fn test_sync_missing_files() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Task 1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // NO files created on disk.
    // This should trigger MissingVision, MissingSpecification, MissingBlueprint, MissingTask.

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(
        report
            .inconsistencies
            .iter()
            .any(|inc| matches!(inc, Inconsistency::MissingVision))
    );
    assert!(report.inconsistencies.iter().any(|inc| matches!(inc, Inconsistency::MissingSpecification { specification_id } if specification_id == "S0001")));
    assert!(report.inconsistencies.iter().any(|inc| matches!(inc, Inconsistency::MissingBlueprint { specification_id, blueprint_id } if specification_id == "S0001" && blueprint_id == "B001")));
    assert!(report.inconsistencies.iter().any(|inc| matches!(inc, Inconsistency::MissingTask { specification_id, blueprint_id, task_id } if specification_id == "S0001" && blueprint_id == "B001" && task_id == "T01")));

    Ok(())
}

#[test]
fn test_sync_markdown_task_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        version: "0.1.0".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S0001".to_string(),
            title: "Spec 1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B001".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T01".to_string(),
                    title: "Task 1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let tasks_dir = project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&tasks_dir)?;

    // Write a Markdown task file
    let task_md = r#"# T01: Markdown Task
## 1. EARS REQUIREMENTS
- Ubiquitous: Something SHALL happen.

<!--
{
  "id": "T01",
  "title": "Markdown Task",
  "specification": "S0001",
  "blueprint": "B001",
  "depends_on": [],
  "blocks": []
}
-->
"#;
    std::fs::write(tasks_dir.join("T01.md"), task_md)?;

    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/specification.md"),
        "# S0001",
    )?;
    std::fs::write(
        project_root.join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
        "# B001",
    )?;

    std::fs::write(project_root.join("forge/registry/vision.md"), "# Vision")?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    assert!(
        report.is_empty(),
        "Report should be empty for valid Markdown task: {:?}",
        report.inconsistencies
    );

    Ok(())
}

#[test]
fn test_sync_corrupted_vision_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;

    let manifest = Manifest {
        project: "Forge".to_string(),
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    let vision_path = project_root.join("forge/registry/vision.md");
    // Create a directory where vision.md should be to trigger an error during read_to_string or similar
    std::fs::create_dir(&vision_path)?;

    let sync_tool = SyncTool::new(&project_root);
    let report = sync_tool.sync()?;

    let has_corrupted = report
        .inconsistencies
        .iter()
        .any(|inc| matches!(inc, Inconsistency::CorruptedVision { .. }));
    assert!(has_corrupted, "Should report CorruptedVision inconsistency");

    Ok(())
}

#[test]
fn test_sync_robust_root_discovery() -> Result<()> {
    let sandbox = Sandbox::new();
    let project_root = sandbox.path();

    // Create a subdirectory
    let subdir = project_root.join("crates/forge-cli");
    std::fs::create_dir_all(&subdir)?;

    // Setup registry in root
    let manifest_path = project_root.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap())?;
    let manifest = Manifest {
        project: "Forge".to_string(),
        ..Default::default()
    };
    write_manifest(&manifest_path, &manifest)?;

    // Initialize SyncTool with subdir
    let sync_tool = SyncTool::new(&subdir);

    // Should now pass because it finds the root
    let res = sync_tool.sync();
    assert!(
        res.is_ok(),
        "SyncTool::sync() should succeed when initialized from a subdirectory: {:?}",
        res.err()
    );

    Ok(())
}

#[test]
fn test_sync_report_display() -> Result<()> {
    let mut report = SyncReport::default();
    report.inconsistencies.push(Inconsistency::MissingVision);
    report.ears_warnings.push("Warning 1".to_string());

    let s = format!("{}", report);
    assert!(s.contains("Initiating Facility Synchronization Audit"));
    assert!(s.contains("MISSING_FILE: Product Vision"));
    assert!(s.contains("Warning 1"));
    assert!(s.contains("Audit failed with 1 inconsistencies found"));

    let empty_report = SyncReport::default();
    let s2 = format!("{}", empty_report);
    assert!(s2.contains("Registry consistency audit PASSED"));

    Ok(())
}

#[test]
fn test_sync_dangling_block() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    let spec_id = "S0001";
    let bp_id = "B001";
    let bp_dir = reg_dir
        .join("specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id);
    fs::create_dir_all(bp_dir.join("tasks")).unwrap();

    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: spec_id.to_string(),
        blueprints: vec![BlueprintEntry {
            id: bp_id.to_string(),
            tasks: vec![TaskEntry {
                id: "T01".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(
        reg_dir
            .join("specifications")
            .join(spec_id)
            .join("specification.md"),
        "# S1",
    )
    .unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B1").unwrap();

    let task = Task {
        id: "T01".to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        blocks: vec!["NON_EXISTENT".to_string()],
        ..Default::default()
    };
    fs::write(
        bp_dir.join("tasks/T01.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::DanglingBlock { .. }))
    );

    Ok(())
}

#[test]
fn test_sync_self_reference_block() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    let spec_id = "S0001";
    let bp_id = "B001";
    let bp_dir = reg_dir
        .join("specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id);
    fs::create_dir_all(bp_dir.join("tasks")).unwrap();

    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: spec_id.to_string(),
        blueprints: vec![BlueprintEntry {
            id: bp_id.to_string(),
            tasks: vec![TaskEntry {
                id: "T01".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(
        reg_dir
            .join("specifications")
            .join(spec_id)
            .join("specification.md"),
        "# S1",
    )
    .unwrap();
    fs::write(bp_dir.join("blueprint.md"), "# B1").unwrap();

    let task = Task {
        id: "T01".to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        blocks: vec!["T01".to_string()],
        ..Default::default()
    };
    fs::write(
        bp_dir.join("tasks/T01.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::SelfReference { .. }))
    );

    Ok(())
}

#[test]
#[cfg(unix)]
fn test_sync_unreadable_files() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks")).unwrap();

    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    let spec_file = reg_dir.join("specifications/S1/specification.md");
    fs::write(&spec_file, "# S1").unwrap();
    let bp_file = reg_dir.join("specifications/S1/blueprints/B1/blueprint.md");
    fs::create_dir_all(bp_file.parent().unwrap()).unwrap();
    fs::write(&bp_file, "# B1").unwrap();
    let task_file = reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.json");
    fs::write(&task_file, "{ invalid }").unwrap();

    // Make spec file unreadable
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&spec_file)?.permissions();
        perms.set_mode(0o000);
        fs::set_permissions(&spec_file, perms)?;
    }

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    println!("Inconsistencies: {:?}", report.inconsistencies);
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedSpecification { .. }))
    );
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedTask { .. }))
    );

    // Cleanup permissions for sandbox deletion
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&spec_file)?.permissions();
        perms.set_mode(0o644);
        fs::set_permissions(&spec_file, perms)?;
    }

    Ok(())
}

#[test]
fn test_sync_skips_non_task_files() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks")).unwrap();

    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![BlueprintEntry {
            id: "B1".to_string(),
            tasks: vec![TaskEntry {
                id: "T1".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1").unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
        "# B1",
    )
    .unwrap();

    // Valid task
    let task = Task {
        id: "T1".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.json"),
        serde_json::to_string(&task)?,
    )
    .unwrap();

    // Random file that should be ignored
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/tasks/notes.txt"),
        "random stuff",
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(report.inconsistencies.is_empty());

    Ok(())
}

#[test]
fn test_sync_tasks_is_file() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");

    // Setup manifest with BP1
    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![BlueprintEntry {
            id: "B1".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    });
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1")).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1").unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
        "# B1",
    )
    .unwrap();

    let tasks_path = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::write(&tasks_path, "not a directory").unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedBlueprint { .. }))
    );

    Ok(())
}

#[test]
fn test_sync_corrupted_manifest() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    fs::write(reg_dir.join("manifest.json"), "invalid json").unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(
        report
            .inconsistencies
            .iter()
            .any(|i| matches!(i, Inconsistency::CorruptedManifest { .. }))
    );

    // Verify Display
    let report_str = format!("{}", report);
    assert!(report_str.contains("CORRUPTED: manifest.json could not be parsed"));

    Ok(())
}

#[test]
fn test_sync_report_display_with_warnings() -> Result<()> {
    let mut report = SyncReport::default();
    report.inconsistencies.push(Inconsistency::MissingVision);
    report.ears_warnings.push("Invalid EARS syntax".to_string());

    let display = format!("{}", report);
    assert!(display.contains("⚠ MISSING_FILE: Product Vision (vision.md) missing on disk."));
    assert!(display.contains("EARS Syntax Compliance Report:"));
    assert!(display.contains("- Invalid EARS syntax"));
    assert!(display.contains("✖ Audit failed with 1 inconsistencies found."));

    Ok(())
}

#[test]
fn test_sync_task_semantic_validation_failure() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks")).unwrap();

    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1").unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
        "# B1",
    )
    .unwrap();

    // Task with invalid EARS (should fail SpecificationValidator::validate_task)
    let task = Task {
        id: "T1".to_string(),
        title: "T1".to_string(),
        ears_requirements: vec!["The system shall invalid requirement".to_string()],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.json"),
        serde_json::to_string(&task)?,
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;

    assert!(!report.ears_warnings.is_empty());
    assert!(
        report
            .ears_warnings
            .iter()
            .any(|w| w.contains("Invalid EARS syntax"))
    );

    Ok(())
}

#[test]
fn test_sync_cross_blueprint_dependency_unambiguous() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");

    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![
            BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            BlueprintEntry {
                id: "B2".to_string(),
                tasks: vec![TaskEntry {
                    id: "T2".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks")).unwrap();
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B2/tasks")).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1").unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
        "# B1",
    )
    .unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B2/blueprint.md"),
        "# B2",
    )
    .unwrap();

    // T2 in B2
    let task2 = Task {
        id: "T2".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B2/tasks/T2.json"),
        serde_json::to_string(&task2)?,
    )
    .unwrap();

    // T1 in B1 depends on T2 (unambiguous search across S1)
    let task1 = Task {
        id: "T1".to_string(),
        depends_on: vec!["T2".to_string()],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.json"),
        serde_json::to_string(&task1)?,
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(report.inconsistencies.is_empty());

    Ok(())
}

#[test]
fn test_sync_cross_blueprint_block_unambiguous() -> Result<()> {
    let sandbox = Sandbox::new();
    let root = sandbox.path();
    let reg_dir = root.join("forge/registry");

    let mut manifest = Manifest::default();
    manifest.specifications.push(SpecificationEntry {
        id: "S1".to_string(),
        blueprints: vec![
            BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            BlueprintEntry {
                id: "B2".to_string(),
                tasks: vec![TaskEntry {
                    id: "T2".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks")).unwrap();
    fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B2/tasks")).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )
    .unwrap();
    fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();
    fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1").unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
        "# B1",
    )
    .unwrap();
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B2/blueprint.md"),
        "# B2",
    )
    .unwrap();

    // T2 in B2
    let task2 = Task {
        id: "T2".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B2/tasks/T2.json"),
        serde_json::to_string(&task2)?,
    )
    .unwrap();

    // T1 in B1 blocks T2 (unambiguous search across S1)
    let task1 = Task {
        id: "T1".to_string(),
        blocks: vec!["T2".to_string()],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.json"),
        serde_json::to_string(&task1)?,
    )
    .unwrap();

    let sync_tool = SyncTool::new(&root);
    let report = sync_tool.sync()?;
    assert!(report.inconsistencies.is_empty());

    Ok(())
}
