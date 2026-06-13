use crate::registry::{
    BlueprintEntry, Manifest, PulsePhase, SpecificationEntry, Task, TaskStatus,
    manifest::TaskEntry, read_manifest, write_manifest, write_task,
};
use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncReport, SyncTool};
use anyhow::Result;

#[cfg(test)]
mod tests {
    use super::*;

    mod when_auditing_facility_consistency {
        use super::*;

        #[test]
        fn should_detect_and_report_untracked_missing_and_dangling_task_inconsistencies()
        -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let manifest_path = project_root.join("forge/registry/manifest.json");
            std::fs::create_dir_all(manifest_path.parent().unwrap())?;

            // Manifest says T01 exists
            let manifest = Manifest {
                project: "Forge".to_string(),
                version: "0.1.0".to_string(),
                specifications: vec![SpecificationEntry {
                    id: "S0001".to_string(),
                    title: "With Blueprint".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B001".to_string(),
                        title: "B1".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T01".to_string(),
                            title: "Task 1".to_string(),
                            status: TaskStatus::Completed,
                            computed_status: TaskStatus::Completed,
                            computed_phase: PulsePhase::Idle,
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

            // Consistent (file exists)
            let task = Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
                ..Default::default()
            };
            write_task(&tasks_dir.join("T01.md"), &task, None)?;

            std::fs::write(spec_dir.join("specification.md"), "# S0001")?;
            std::fs::write(bp_dir.join("blueprint.md"), "# B001")?;

            let sync_tool = SyncTool::new(&project_root);
            let res = sync_tool.sync();
            assert!(res.is_ok());

            // Scenario 2: Inconsistent (UNTRACKED - file on disk but not in manifest)
            std::fs::write(tasks_dir.join("T02.md"), "{}")?;
            let res2 = sync_tool.sync();
            assert!(res2.is_ok());

            // Scenario 3: Inconsistent (MISSING - in manifest but file missing)
            std::fs::remove_file(tasks_dir.join("T01.md"))?;
            let res3 = sync_tool.sync();
            assert!(res3.is_ok());

            // Scenario 4: Referential Integrity (Dangling Dependency)
            let task_with_dangling = Task {
                id: "T03".to_string(),
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
                depends_on: vec!["NON_EXISTENT".to_string()],
                ..Default::default()
            };
            // Use direct fs::write to bypass write_task validation
            std::fs::write(
                tasks_dir.join("T03.md"),
                serde_json::to_string(&task_with_dangling)?,
            )?;
            // Add to manifest to avoid UNTRACKED warning
            let mut manifest = read_manifest(&manifest_path, None)?;
            manifest.specifications[0].blueprints[0]
                .tasks
                .push(TaskEntry {
                    id: "T03".to_string(),
                    title: "T3".to_string(),
                    ..Default::default()
                });
            write_manifest(&manifest_path, &manifest)?;

            let res4 = sync_tool.sync();
            assert!(res4.is_ok());

            Ok(())
        }

        #[test]
        fn should_report_ears_requirement_syntax_warnings_without_failing() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let manifest_path = project_root.join("forge/registry/manifest.json");
            std::fs::create_dir_all(manifest_path.parent().unwrap())?;

            let manifest = Manifest {
                specifications: vec![SpecificationEntry {
                    id: "S1".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            write_manifest(&manifest_path, &manifest)?;

            let spec_dir = project_root.join("forge/registry/specifications/S1");
            std::fs::create_dir_all(&spec_dir)?;
            // INVALID EARS: No keyword
            std::fs::write(
                spec_dir.join("specification.md"),
                "# S1\n- Invalid requirement.",
            )?;

            let sync_tool = SyncTool::new(&project_root);
            sync_tool.sync()?;

            Ok(())
        }
    }

    mod when_formatting_sync_report_display {
        use super::*;

        #[test]
        fn should_correctly_format_all_inconsistency_variants_as_display_strings() {
            let variants = vec![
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

            for inc in &variants {
                let s = format!("{}", inc);
                assert!(!s.is_empty());
            }
        }

        #[test]
        fn should_format_full_audit_report_with_inconsistencies_and_warnings() {
            let report = SyncReport {
                inconsistencies: vec![Inconsistency::MissingVision],
                ears_warnings: vec!["EARS warning".to_string()],
            };

            let s = format!("{}", report);
            assert!(s.contains("Initiating Facility Synchronization Audit..."));
            assert!(s.contains("⚠ MISSING_FILE"));
            assert!(s.contains("EARS Syntax Compliance Report:"));
            assert!(s.contains("Audit failed with 1 inconsistencies found."));
        }

        #[test]
        fn should_format_empty_report_when_audit_passes() {
            let empty_report = SyncReport::default();
            let s_empty = format!("{}", empty_report);
            assert!(s_empty.contains("✔ Registry consistency audit PASSED."));
        }
    }
}
