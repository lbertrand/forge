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

    mod when_auditing_corrupted_assets {
        use super::*;

        #[test]
        fn should_report_inconsistency_when_task_file_has_invalid_format() -> Result<()> {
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

            let tasks_dir =
                project_root.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            std::fs::create_dir_all(&tasks_dir)?;

            // Write a corrupted file
            std::fs::write(tasks_dir.join("T01.md"), "{ invalid content }")?;

            // Also write specification.md and blueprint.md to avoid MISSING_FILE warnings for them
            std::fs::write(
                project_root.join("forge/registry/specifications/S0001/specification.md"),
                "# S0001",
            )?;
            std::fs::write(
                project_root
                    .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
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
        fn should_report_inconsistency_when_specification_file_fails_to_read() -> Result<()> {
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
        fn should_report_inconsistency_when_blueprint_file_fails_to_read() -> Result<()> {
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
        fn should_report_inconsistency_when_vision_file_fails_to_read() -> Result<()> {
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
            // Create a directory where vision.md should be to trigger an error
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
        fn should_report_inconsistency_when_vision_file_is_corrupted_on_isolated_vision_sync()
        -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let reg_dir = root.join("forge/registry");
            fs::create_dir_all(&reg_dir)?;

            // Create a directory named vision.md to cause a read error
            fs::create_dir(reg_dir.join("vision.md"))?;

            let sync_tool = SyncTool::new(&root);
            let mut val_report = crate::validator::ValidationReport::default();
            let inconsistencies = sync_tool.sync_vision(&mut val_report);

            assert!(
                inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::CorruptedVision { .. }))
            );
            Ok(())
        }

        #[test]
        fn should_report_inconsistency_when_manifest_json_is_corrupted() -> Result<()> {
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
        fn should_report_multiple_corruptions_when_spec_and_blueprint_are_both_unreadable()
        -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let reg_dir = root.join("forge/registry");
            fs::create_dir_all(&reg_dir).unwrap();

            let spec_id = "S0001";
            let bp_id = "B001";

            let spec_dir = reg_dir.join("specifications").join(spec_id);
            let bp_dir = spec_dir.join("blueprints").join(bp_id);
            fs::create_dir_all(bp_dir.join("tasks")).unwrap();

            // Create manifest
            let manifest = serde_json::json!({
                "project": "test",
                "version": "0.1.0",
                "specifications": [
                    {
                        "id": spec_id,
                        "title": "Spec 1",
                        "blueprints": [
                            {
                                "id": bp_id,
                                "title": "BP 1",
                                "tasks": []
                            }
                        ]
                    }
                ]
            });
            fs::write(
                reg_dir.join("manifest.json"),
                serde_json::to_string(&manifest)?,
            )
            .unwrap();
            fs::write(reg_dir.join("vision.md"), "# Vision").unwrap();

            // Corrupted spec & bp
            use std::io::Write;
            {
                let mut file = fs::File::create(spec_dir.join("specification.md"))?;
                file.write_all(&[0xff, 0xff, 0xff])?;
            }
            {
                let mut file = fs::File::create(bp_dir.join("blueprint.md"))?;
                file.write_all(&[0xff, 0xff, 0xff])?;
            }

            let sync_tool = SyncTool::new(&root);
            let report = sync_tool.sync()?;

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
                    .any(|i| matches!(i, Inconsistency::CorruptedBlueprint { .. }))
            );

            Ok(())
        }

        #[test]
        #[cfg(unix)]
        fn should_report_inconsistency_when_specification_file_has_no_read_permissions()
        -> Result<()> {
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
            let task_file = reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md");
            fs::write(&task_file, "# T1").unwrap();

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

            // Cleanup permissions for sandbox deletion
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(&spec_file)?.permissions();
                perms.set_mode(0o644);
                fs::set_permissions(&spec_file, perms)?;
            }

            Ok(())
        }
    }

    mod when_validating_task_semantics {
        use super::*;

        #[test]
        fn should_report_ears_warnings_when_task_requirements_fail_syntax_validation() -> Result<()>
        {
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

            // Task with invalid EARS (should fail SpecificationValidator::validate_task)
            let task = Task {
                id: "T1".to_string(),
                title: "T1".to_string(),
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
                ears_requirements: vec!["The system shall invalid requirement".to_string()],
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md"),
                task.to_markdown(),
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
        fn should_report_inconsistency_when_task_validation_returns_error() -> Result<()> {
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

            let task_path = bp_dir.join("tasks/T01.md");
            let task = Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
                ..Default::default()
            };
            std::fs::write(&task_path, task.to_markdown())?;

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
    }

    mod when_auditing_blueprints {
        use super::*;

        #[test]
        #[cfg(unix)]
        fn should_report_blueprint_corruption_if_tasks_directory_is_unreadable() -> Result<()> {
            use std::os::unix::fs::PermissionsExt;
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let bp_dir = root.join("forge/registry/specifications/S0001/blueprints/B001");
            let tasks_dir = bp_dir.join("tasks");
            fs::create_dir_all(&tasks_dir)?;
            fs::write(bp_dir.join("blueprint.md"), "# B001")?;

            // Make it unreadable
            let mut perms = fs::metadata(&tasks_dir)?.permissions();
            perms.set_mode(0o000);
            fs::set_permissions(&tasks_dir, perms)?;

            let sync_tool = SyncTool::new(&root);
            let mut report = crate::validator::ValidationReport::default();
            let manifest_path = root.join("forge/registry/manifest.json");
            std::fs::create_dir_all(manifest_path.parent().unwrap())?;
            let manifest = Manifest {
                project: "Forge".to_string(),
                version: "0.1.0".to_string(),
                specifications: vec![SpecificationEntry {
                    id: "S0001".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B001".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            write_manifest(&manifest_path, &manifest)?;
            let res = sync_tool.sync_blueprint("S0001", "B001", &mut report, &manifest);

            // Restore permissions so sandbox can clean up
            let mut perms = fs::metadata(&tasks_dir)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&tasks_dir, perms)?;

            assert!(
                res.inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::CorruptedBlueprint { .. }))
            );
            Ok(())
        }

        #[test]
        fn should_report_task_corruption_if_tasks_dir_contains_invalid_content() -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let bp_dir = root.join("forge/registry/specifications/S0001/blueprints/B001");
            let tasks_dir = bp_dir.join("tasks");
            fs::create_dir_all(&tasks_dir)?;
            fs::write(bp_dir.join("blueprint.md"), "# B001")?;

            // Create a file that fails read_task (e.g. invalid content)
            fs::write(tasks_dir.join("T01.md"), "{ invalid }")?;

            let sync_tool = SyncTool::new(&root);
            let mut report = crate::validator::ValidationReport::default();
            let manifest_path = root.join("forge/registry/manifest.json");
            std::fs::create_dir_all(manifest_path.parent().unwrap())?;
            let manifest = Manifest {
                project: "Forge".to_string(),
                version: "0.1.0".to_string(),
                specifications: vec![SpecificationEntry {
                    id: "S0001".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B001".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            write_manifest(&manifest_path, &manifest)?;
            let res = sync_tool.sync_blueprint("S0001", "B001", &mut report, &manifest);

            assert!(
                res.inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::CorruptedTask { .. }))
            );
            Ok(())
        }

        #[test]
        fn should_report_task_corruption_if_tasks_dir_contains_empty_file() -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let bp_dir = root.join("forge/registry/specifications/S0001/blueprints/B001");
            let tasks_dir = bp_dir.join("tasks");
            fs::create_dir_all(&tasks_dir)?;
            fs::write(bp_dir.join("blueprint.md"), "# B001")?;

            // Empty file triggers read_task error (Missing ID and Title)
            let task_md = "";
            fs::write(tasks_dir.join("T01.md"), task_md)?;

            let sync_tool = SyncTool::new(&root);
            let mut report = crate::validator::ValidationReport::default();
            let manifest_path = root.join("forge/registry/manifest.json");
            std::fs::create_dir_all(manifest_path.parent().unwrap())?;
            let manifest = Manifest {
                project: "Forge".to_string(),
                version: "0.1.0".to_string(),
                specifications: vec![SpecificationEntry {
                    id: "S0001".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B001".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            write_manifest(&manifest_path, &manifest)?;
            let res = sync_tool.sync_blueprint("S0001", "B001", &mut report, &manifest);

            assert!(
                res.inconsistencies
                    .iter()
                    .any(|i| matches!(i, Inconsistency::CorruptedTask { .. }))
            );
            Ok(())
        }
    }
}
