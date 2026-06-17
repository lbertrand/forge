use crate::registry::{
    BlueprintEntry, Manifest, SpecificationEntry, Task, manifest::TaskEntry, write_manifest,
};
use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncTool};
use anyhow::Result;
use std::fs;

#[cfg(test)]
mod tests {
    use super::*;

    mod when_resolving_referential_integrity {
        use super::*;

        #[test]
        fn should_report_dangling_dependencies_for_cross_blueprint_dependency_reference()
        -> Result<()> {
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
                        tasks_dir.join(format!("{}.md", task_id)),
                        task.to_markdown(),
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

            // There should be a dangling dependency reported because cross-blueprint reference is disallowed
            let dangling = report
                .inconsistencies
                .iter()
                .find(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
            assert!(
                dangling.is_some(),
                "Should report dangling dependency for disallowed cross-blueprint reference"
            );

            Ok(())
        }

        #[test]
        fn should_resolve_local_task_id_dependency() -> Result<()> {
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

            let tasks_dir =
                project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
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
                    tasks_dir.join(format!("{}.md", task_id)),
                    task.to_markdown(),
                )?;
            }

            std::fs::write(
                project_root.join("forge/registry/specifications/S0001/specification.md"),
                "# S1",
            )?;
            std::fs::write(
                project_root
                    .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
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
        fn should_fail_on_global_ids_referencing_cross_blueprint() -> Result<()> {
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
                    tasks_dir.join(format!("{}.md", task_id)),
                    task.to_markdown(),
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

            let dangling_dep = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
            let dangling_block = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingBlock { .. }));
            assert!(
                dangling_dep,
                "Should report dangling dependency because cross-blueprint global dependency is disallowed"
            );
            assert!(
                dangling_block,
                "Should report dangling block because cross-blueprint global block is disallowed"
            );

            Ok(())
        }

        #[test]
        fn should_fail_on_cross_blueprint_search_with_short_ids() -> Result<()> {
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
                    tasks_dir.join(format!("{}.md", task_id)),
                    task.to_markdown(),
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

            let dangling_dep = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
            let dangling_block = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingBlock { .. }));
            assert!(
                dangling_dep,
                "Should report dangling dependency because cross-blueprint dependencies are disallowed"
            );
            assert!(
                dangling_block,
                "Should report dangling block because cross-blueprint blocks are disallowed"
            );

            Ok(())
        }

        #[test]
        fn should_fail_on_cross_blueprint_short_id_due_to_local_constraint() -> Result<()> {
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
                    tasks_dir.join(format!("{}.md", task_id)),
                    task.to_markdown(),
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

            let dangling_dep = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
            let dangling_block = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingBlock { .. }));
            assert!(
                dangling_dep,
                "Should report dangling dependency because cross-blueprint dependency is disallowed"
            );
            assert!(
                dangling_block,
                "Should report dangling block because cross-blueprint block is disallowed"
            );

            Ok(())
        }

        #[test]
        fn should_fail_on_cross_blueprint_dependency() -> Result<()> {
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
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B2/blueprint.md"),
                "# B2",
            )
            .unwrap();

            // T2 in B2
            let task2 = Task {
                id: "T2".to_string(),
                blueprint: "B2".to_string(),
                specification: "S1".to_string(),
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B2/tasks/T2.md"),
                task2.to_markdown(),
            )
            .unwrap();

            // T1 in B1 depends on T2 (unambiguous search across S1)
            let task1 = Task {
                id: "T1".to_string(),
                blueprint: "B1".to_string(),
                specification: "S1".to_string(),
                depends_on: vec!["T2".to_string()],
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md"),
                task1.to_markdown(),
            )
            .unwrap();

            let sync_tool = SyncTool::new(&root);
            let report = sync_tool.sync()?;
            let dangling = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingDependency { .. }));
            assert!(
                dangling,
                "Should report dangling dependency for cross-blueprint target"
            );

            Ok(())
        }

        #[test]
        fn should_fail_on_cross_blueprint_block() -> Result<()> {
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
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B2/blueprint.md"),
                "# B2",
            )
            .unwrap();

            // T2 in B2
            let task2 = Task {
                id: "T2".to_string(),
                blueprint: "B2".to_string(),
                specification: "S1".to_string(),
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B2/tasks/T2.md"),
                task2.to_markdown(),
            )
            .unwrap();

            // T1 in B1 blocks T2 (unambiguous search across S1)
            let task1 = Task {
                id: "T1".to_string(),
                blueprint: "B1".to_string(),
                specification: "S1".to_string(),
                blocks: vec!["T2".to_string()],
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md"),
                task1.to_markdown(),
            )
            .unwrap();

            let sync_tool = SyncTool::new(&root);
            let report = sync_tool.sync()?;
            let dangling = report
                .inconsistencies
                .iter()
                .any(|inc| matches!(inc, Inconsistency::DanglingBlock { .. }));
            assert!(
                dangling,
                "Should report dangling block for cross-blueprint target"
            );

            Ok(())
        }
    }

    mod when_detecting_integrity_violations {
        use super::*;

        #[test]
        fn should_report_untracked_and_referential_inconsistencies() -> Result<()> {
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
            std::fs::write(tasks_dir.join("T01.md"), t01.to_markdown())?;

            // 2. Untracked Task T02 (on disk but not in manifest)
            let t02 = Task {
                id: "T02".to_string(),
                specification: "S0001".to_string(),
                blueprint: "B001".to_string(),
                ..Default::default()
            };
            std::fs::write(tasks_dir.join("T02.md"), t02.to_markdown())?;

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
        fn should_report_missing_registry_files() -> Result<()> {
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
        fn should_report_dangling_blocks() -> Result<()> {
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
            fs::write(bp_dir.join("tasks/T01.md"), task.to_markdown()).unwrap();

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
        fn should_report_self_referential_blocks() -> Result<()> {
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
            fs::write(bp_dir.join("tasks/T01.md"), task.to_markdown()).unwrap();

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
        fn should_report_referential_integrity_failures() -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let reg_dir = root.join("forge/registry");
            fs::create_dir_all(reg_dir.join("specifications/S0001/blueprints/B001/tasks"))?;

            fs::write(reg_dir.join("vision.md"), "# Vision")?;
            fs::write(
                reg_dir.join("specifications/S0001/specification.md"),
                "# S0001",
            )?;
            fs::write(
                reg_dir.join("specifications/S0001/blueprints/B001/blueprint.md"),
                "# B001",
            )?;

            let task1 = crate::registry::Task {
                id: "T01".to_string(),
                title: "Task 1".to_string(),
                specification: "S0001".to_string(),
                blueprint: "B001".to_string(),
                depends_on: vec!["MISSING".to_string()],
                blocks: vec!["T01".to_string(), "MISSING_BLOCK".to_string()],
                ears_requirements: vec!["Ubiquitous: The system shall work.".to_string()],
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S0001/blueprints/B001/tasks/T01.md"),
                task1.to_markdown(),
            )?;

            let manifest = serde_json::json!({
                "project": "test",
                "version": "0.1.0",
                "specifications": [{
                    "id": "S0001",
                    "title": "Spec 1",
                    "blueprints": [
                        { "id": "B001", "title": "BP 1", "tasks": [{ "id": "T01", "title": "Task 1" }] }
                    ]
                }]
            });
            fs::write(
                reg_dir.join("manifest.json"),
                serde_json::to_string(&manifest)?,
            )?;

            let sync_tool = SyncTool::new(&root);
            let report = sync_tool.sync()?;

            assert!(
                report
                    .inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::DanglingDependency { .. }))
            );
            assert!(
                report
                    .inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::SelfReference { .. }))
            );
            assert!(
                report
                    .inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::DanglingBlock { .. }))
            );
            Ok(())
        }
    }
}
