use crate::registry::{
    BlueprintEntry, Manifest, SpecificationEntry, Task, manifest::TaskEntry, write_manifest,
    write_task,
};
use crate::sandbox::Sandbox;
use crate::sync::{Inconsistency, SyncTool};
use anyhow::Result;
use std::fs;

#[cfg(test)]
mod tests {
    use super::*;

    mod when_auditing_blueprints {
        use super::*;

        #[test]
        fn should_discover_tasks_in_blueprint() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let spec_id = "S0001";
            let bp_id = "B001";
            let bp_dir = project_root.join(format!(
                "forge/registry/specifications/{}/blueprints/{}",
                spec_id, bp_id
            ));
            std::fs::create_dir_all(bp_dir.join("tasks"))?;
            let blueprint_path = bp_dir.join("blueprint.md");
            std::fs::write(&blueprint_path, "# B001")?;

            let task = Task {
                id: "T01".to_string(),
                blueprint: bp_id.to_string(),
                title: "Test Task".to_string(),
                ..Default::default()
            };
            write_task(&bp_dir.join("tasks/T01.md"), &task, None)?;

            let manifest = Manifest {
                specifications: vec![SpecificationEntry {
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
                }],
                ..Default::default()
            };
            let sync_tool = SyncTool::new(project_root);
            let mut report = crate::validator::ValidationReport::default();
            let res = sync_tool.sync_blueprint(spec_id, bp_id, &mut report, &manifest);

            assert!(!res.is_missing);
            assert_eq!(res.task_entries.len(), 1);
            assert_eq!(res.task_entries[0].id, "T01");
            assert_eq!(res.task_entries[0].title, "Test Task");

            // Verify Markdown remained immutable (not patched)
            let content = std::fs::read_to_string(&blueprint_path)?;
            assert!(!content.contains("TASK LIST"));

            Ok(())
        }

        #[test]
        fn should_report_blueprint_not_found() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let manifest = Manifest::default();
            let sync_tool = SyncTool::new(project_root);
            let mut report = crate::validator::ValidationReport::default();
            let res = sync_tool.sync_blueprint("S_MISSING", "B_MISSING", &mut report, &manifest);
            assert!(res.is_missing);
            assert!(res.task_entries.is_empty());
            Ok(())
        }

        #[test]
        fn should_warn_about_invalid_ears_requirements_in_blueprint() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let spec_id = "S0001";
            let bp_id = "B001";
            let bp_dir = project_root.join(format!(
                "forge/registry/specifications/{}/blueprints/{}",
                spec_id, bp_id
            ));
            std::fs::create_dir_all(bp_dir.join("tasks"))?;
            let blueprint_path = bp_dir.join("blueprint.md");

            // Invalid EARS in blueprint - must be in section 2
            std::fs::write(
                &blueprint_path,
                "# B001\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n",
            )?;

            let manifest = Manifest {
                specifications: vec![SpecificationEntry {
                    id: spec_id.to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: bp_id.to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            let sync_tool = SyncTool::new(project_root);
            let mut report = crate::validator::ValidationReport::default();
            sync_tool.sync_blueprint(spec_id, bp_id, &mut report, &manifest);
            assert!(!report.ears_warnings.is_empty());
            Ok(())
        }

        #[test]
        fn should_report_corruption_if_tasks_path_is_a_file() -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let reg_dir = root.join("forge/registry");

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
                    .any(|i| matches!(i, Inconsistency::CorruptedBlueprint { blueprint_id, .. } if blueprint_id == "B1"))
            );

            Ok(())
        }

        #[test]
        fn should_skip_non_task_files_during_discovery() -> Result<()> {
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
            fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1").unwrap();
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
                "# B1",
            )
            .unwrap();

            // Valid task
            let task = Task {
                id: "T1".to_string(),
                blueprint: "B1".to_string(),
                specification: "S1".to_string(),
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md"),
                task.to_markdown(),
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
    }

    mod when_auditing_specifications {
        use super::*;

        #[test]
        fn should_not_patch_specification_status_to_verified() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let spec_dir = project_root.join("forge/registry/specifications/S0001");
            std::fs::create_dir_all(&spec_dir)?;
            let spec_path = spec_dir.join("specification.md");
            std::fs::write(&spec_path, "# S0001\nStatus: DRAFT\n")?;

            let sync_tool = SyncTool::new(project_root);
            let mut report = crate::validator::ValidationReport::default();
            let inc = sync_tool.sync_specification("S0001", &mut report);
            assert!(inc.is_none());

            let content = std::fs::read_to_string(&spec_path)?;
            // Should NOT be patched to VERIFIED
            assert!(content.contains("Status: DRAFT"));
            Ok(())
        }

        #[test]
        fn should_report_specification_not_found() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let sync_tool = SyncTool::new(project_root);
            let mut report = crate::validator::ValidationReport::default();
            let inc = sync_tool.sync_specification("missing", &mut report);
            assert!(matches!(
                inc,
                Some(Inconsistency::MissingSpecification { specification_id }) if specification_id == "missing"
            ));
            Ok(())
        }

        #[test]
        fn should_warn_about_invalid_ears_requirements_in_specification() -> Result<()> {
            let sandbox = Sandbox::new();
            let project_root = sandbox.path();

            let spec_dir = project_root.join("forge/registry/specifications/S0001");
            std::fs::create_dir_all(&spec_dir)?;
            let spec_path = spec_dir.join("specification.md");
            std::fs::write(
                &spec_path,
                "# S0001\n\n## 2. FUNCTIONAL REQUIREMENTS\n- Invalid shall\n",
            )?;

            let sync_tool = SyncTool::new(project_root);
            let mut report = crate::validator::ValidationReport::default();
            sync_tool.sync_specification("S0001", &mut report);
            assert!(!report.ears_warnings.is_empty());
            Ok(())
        }
    }

    mod when_initializing_sync_tool {
        use super::*;

        #[test]
        fn should_initialize_successfully_without_registry_root() -> Result<()> {
            let temp = tempfile::tempdir()?;
            let sync_tool = SyncTool::new(temp.path());
            assert_eq!(sync_tool.project_root, temp.path());
            Ok(())
        }

        #[test]
        fn should_discover_forge_root_robustly_from_subdirectories() -> Result<()> {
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
    }

    mod when_syncing_tasks {
        use super::*;

        #[test]
        fn should_parse_markdown_task_files() -> Result<()> {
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
                project_root
                    .join("forge/registry/specifications/S0001/blueprints/B001/blueprint.md"),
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
        fn should_handle_completed_task_status_correctly() -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let reg_dir = root.join("forge/registry");
            fs::create_dir_all(&reg_dir).unwrap();

            let spec_id = "S0001";
            let bp_id = "B001";
            let task_id = "T01";

            let spec_dir = reg_dir.join("specifications").join(spec_id);
            let bp_dir = spec_dir.join("blueprints").join(bp_id);
            let tasks_dir = bp_dir.join("tasks");
            fs::create_dir_all(&tasks_dir).unwrap();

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
                                "tasks": [
                                    { "id": task_id, "title": "Task 1", "status": "COMPLETED" }
                                ]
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
            fs::write(spec_dir.join("specification.md"), "# Spec").unwrap();
            fs::write(bp_dir.join("blueprint.md"), "# Blueprint").unwrap();

            // Create task file
            let task = crate::registry::Task {
                id: task_id.to_string(),
                blueprint: bp_id.to_string(),
                specification: spec_id.to_string(),
                title: "Task 1".to_string(),
                status: crate::pure::task_machine::TaskStatus::Completed,
                ears_requirements: vec!["Ubiquitous: The system shall work.".to_string()],
                ..Default::default()
            };
            fs::write(
                tasks_dir.join(format!("{}.md", task_id)),
                task.to_markdown(),
            )
            .unwrap();

            let sync_tool = SyncTool::new(&root);
            let report = sync_tool.sync()?;
            if !report.is_empty() {
                println!("Report: {:?}", report);
                println!("Report string: {}", report);
            }
            assert!(report.is_empty());

            Ok(())
        }

        #[test]
        fn should_report_failures_on_complex_dangling_dependencies() -> Result<()> {
            let sandbox = Sandbox::new();
            let root = sandbox.path();
            let reg_dir = root.join("forge/registry");
            fs::create_dir_all(reg_dir.join("specifications/S1/blueprints/B1/tasks"))?;

            fs::write(reg_dir.join("vision.md"), "# Vision")?;
            fs::write(reg_dir.join("specifications/S1/specification.md"), "# S1")?;
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/blueprint.md"),
                "# B1",
            )?;

            let task = Task {
                id: "T1".to_string(),
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
                depends_on: vec!["S1-B1-T1-NON-EXISTENT".to_string()], // Should fail
                ..Default::default()
            };
            fs::write(
                reg_dir.join("specifications/S1/blueprints/B1/tasks/T1.md"),
                task.to_markdown(),
            )?;

            let manifest = Manifest {
                project: "test".to_string(),
                version: "0.1.0".to_string(),
                specifications: vec![SpecificationEntry {
                    id: "S1".to_string(),
                    title: "S1".to_string(),
                    blueprints: vec![BlueprintEntry {
                        id: "B1".to_string(),
                        title: "B1".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T1".to_string(),
                            title: "T1".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            };
            write_manifest(&reg_dir.join("manifest.json"), &manifest)?;

            let sync_tool = SyncTool::new(&root);
            let report = sync_tool.sync()?;

            assert!(!report.inconsistencies.is_empty());
            Ok(())
        }
    }
}
