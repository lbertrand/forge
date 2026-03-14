use crate::registry::read_manifest;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub struct SyncTool {
    project_root: PathBuf,
}

impl SyncTool {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        Self {
            project_root: project_root.as_ref().to_path_buf(),
        }
    }

    pub fn sync(&self) -> Result<()> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;

        // Prune archives if retention policy is defined
        if let Some(retention) = &manifest.config.retention {
            crate::audit::AuditLog::prune_archives(
                &self.project_root,
                retention.archive_retention_days,
            )
            .map_err(|e| println!("Warning: Failed to prune archives: {}", e))
            .ok();
        }

        let mut global_report = crate::validator::ValidationReport::default();

        for spec in &manifest.specifications {
            let status = spec.compute_status(&self.project_root)?;
            self.sync_specification(spec.file.as_str(), &status.to_string(), &mut global_report)?;
            if let Some(blueprint_id) = &spec.blueprint {
                self.sync_blueprint(blueprint_id, &status.to_string(), &mut global_report)?;

                // Write back blueprint manifest to eliminate redundant fields
                let blueprint_path = self
                    .project_root
                    .join("forge/registry/blueprints")
                    .join(blueprint_id)
                    .join("manifest.json");
                if blueprint_path.exists() {
                    let blueprint = crate::registry::read_blueprint(&blueprint_path)?;
                    crate::registry::write_blueprint(&blueprint_path, &blueprint)?;
                }
            }
        }

        // Write back main manifest to eliminate redundant fields
        crate::registry::write_manifest(&manifest_path, &manifest)?;

        // Report Compliance warnings
        if !global_report.ears_warnings.is_empty() {
            println!("\nEARS Syntax Compliance Report:");
            for warning in &global_report.ears_warnings {
                println!("  - {}", warning);
            }
        }

        if !global_report.bdd_warnings.is_empty() {
            println!("\nBDD Scenario Compliance Report:");
            for warning in &global_report.bdd_warnings {
                println!("  - {}", warning);
            }
        }

        if !global_report.is_empty() {
            println!();
        }

        Ok(())
    }

    fn sync_specification(
        &self,
        file_path: &str,
        status: &str,
        report: &mut crate::validator::ValidationReport,
    ) -> Result<()> {
        let full_path = self.project_root.join(file_path);
        if !full_path.exists() {
            return Err(anyhow!("Specification file not found: {:?}", full_path));
        }

        // Validate using consolidated validator (Skip S0000)
        if !file_path.contains("S0000_vision.md") {
            let val_report = crate::validator::SpecificationValidator::validate_markdown(
                &full_path,
                false,
                &self.project_root,
            )?;
            report.append(val_report);
        }

        let content = std::fs::read_to_string(&full_path)?;
        let new_content =
            crate::pure::graph_solver::StatusEngine::patch_markdown_status(&content, status);

        if new_content != content {
            println!(
                "[{}] Status divergence detected. Updating status to '{}'",
                file_path, status
            );
            std::fs::write(&full_path, new_content)?;
        }

        Ok(())
    }

    fn sync_blueprint(
        &self,
        blueprint_id: &str,
        status: &str,
        report: &mut crate::validator::ValidationReport,
    ) -> Result<()> {
        let blueprint_dir = self
            .project_root
            .join(format!("forge/registry/blueprints/{}", blueprint_id));
        let blueprint_path = blueprint_dir.join("blueprint.md");
        if !blueprint_path.exists() {
            return Ok(());
        }

        let tasks_dir = blueprint_dir.join("tasks");
        let mut tasks = Vec::new();
        if tasks_dir.exists() {
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "json") {
                    let task = crate::registry::read_task(&path)?;

                    // Task Validation
                    let task_report = crate::validator::SpecificationValidator::validate_task(
                        &task,
                        &path,
                        &self.project_root,
                    )?;
                    report.append(task_report);

                    tasks.push(task);
                }
            }
        }
        tasks.sort_by(|a, b| a.id.cmp(&b.id));

        // Markdown Validation
        let val_report = crate::validator::SpecificationValidator::validate_markdown(
            &blueprint_path,
            true,
            &self.project_root,
        )?;
        report.append(val_report);

        let content = std::fs::read_to_string(&blueprint_path)?;
        let new_content = crate::pure::graph_solver::StatusEngine::patch_blueprint_markdown(
            &content, status, &tasks,
        );

        if new_content != content {
            println!(
                "[{}] Status/Task List divergence detected. Updating blueprint.",
                blueprint_id
            );
            std::fs::write(&blueprint_path, new_content)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{
        BlueprintStatus, Manifest, SpecificationEntry, Task, write_manifest, write_task,
    };
    use crate::sandbox::Sandbox;

    #[test]
    fn test_sync_spec_status() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        // 1. Setup Manifest
        let manifest_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir)?;
        let manifest_path = manifest_dir.join("manifest.json");

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Infrastructure Foundation".to_string(),
                file: "forge/specifications/S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;

        // 2. Setup Specification Markdown
        let spec_path = project_root.join("forge/specifications/S0001.md");
        std::fs::create_dir_all(spec_path.parent().unwrap())?;
        std::fs::write(
            &spec_path,
            "# S0001: INFRASTRUCTURE FOUNDATION\n\n## 1. STATEMENT OF INTENT\n...",
        )?;

        // 3. Setup Blueprint and Tasks
        let blueprint_path = project_root.join("forge/registry/blueprints/B0001/blueprint.md");
        std::fs::create_dir_all(blueprint_path.parent().unwrap())?;
        std::fs::write(
            &blueprint_path,
            "# B0001: INFRASTRUCTURE FOUNDATION\n\n## 5. TASK LIST\n*The task list is managed dynamically...*",
        )?;

        let blueprint_manifest_path =
            project_root.join("forge/registry/blueprints/B0001/manifest.json");
        let blueprint_manifest = crate::registry::Blueprint {
            id: "B0001".to_string(),
            title: "B1".to_string(),
            specification: "S0001".to_string(),
            status: Some(crate::registry::BlueprintStatus::Approved),
            ..Default::default()
        };
        crate::registry::write_blueprint(&blueprint_manifest_path, &blueprint_manifest)?;

        let task_dir = project_root.join("forge/registry/blueprints/B0001/tasks");
        std::fs::create_dir_all(&task_dir)?;
        let task = Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            title: "Bootstrap Workspace".to_string(),
            status: crate::registry::TaskStatus::Completed,
            depends_on: vec![],
            blocks: vec![],
            ears_requirements: vec![],
            ..Default::default()
        };
        write_task(&task_dir.join("B0001-T01.json"), &task)?;

        // 4. Run Sync
        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        // 5. Verify Spec Status
        let spec_content = std::fs::read_to_string(&spec_path)?;
        assert!(
            spec_content.contains("Status: VERIFIED"),
            "Spec should contain status"
        );

        // 6. Verify Blueprint Task List
        let blueprint_content = std::fs::read_to_string(&blueprint_path)?;
        assert!(
            blueprint_content.contains("| B0001-T01 | Bootstrap Workspace | COMPLETED |"),
            "Blueprint should contain task table"
        );

        Ok(())
    }

    #[test]
    fn test_sync_spec_no_header() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0002".to_string(),
                title: "Title".to_string(),
                file: "S0002.md".to_string(),
                blueprint: None,
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;

        let spec_path = project_root.join("S0002.md");
        std::fs::write(&spec_path, "No header here")?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        let content = std::fs::read_to_string(&spec_path)?;
        assert!(content.starts_with("Status: DRAFT\n\nNo header here"));
        Ok(())
    }

    #[test]
    fn test_sync_spec_not_found() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0003".to_string(),
                title: "Title".to_string(),
                file: "S0003.md".to_string(),
                blueprint: None,
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;

        let sync_tool = SyncTool::new(project_root);
        let result = sync_tool.sync();
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Specification file not found")
        );
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_not_found() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Title".to_string(),
                file: "S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;
        std::fs::write(project_root.join("S0001.md"), "# S0001")?;

        let sync_tool = SyncTool::new(project_root);
        let result = sync_tool.sync();
        assert!(result.is_ok()); // Should not fail if blueprint.md is missing
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_task_list_append() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Title".to_string(),
                file: "S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;
        std::fs::write(project_root.join("S0001.md"), "# S0001")?;

        let blueprint_path = project_root.join("forge/registry/blueprints/B0001/blueprint.md");
        std::fs::create_dir_all(blueprint_path.parent().unwrap())?;
        std::fs::write(&blueprint_path, "# B0001")?;

        let blueprint_manifest_path =
            project_root.join("forge/registry/blueprints/B0001/manifest.json");
        let blueprint_manifest = crate::registry::Blueprint {
            id: "B0001".to_string(),
            title: "B1".to_string(),
            specification: "S0001".to_string(),
            status: Some(crate::registry::BlueprintStatus::Approved),
            ..Default::default()
        };
        crate::registry::write_blueprint(&blueprint_manifest_path, &blueprint_manifest)?;

        let task_dir = project_root.join("forge/registry/blueprints/B0001/tasks");
        std::fs::create_dir_all(&task_dir)?;
        let task = Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: crate::registry::TaskStatus::Completed,
            depends_on: vec![],
            blocks: vec![],
            ears_requirements: vec![],
            ..Default::default()
        };
        write_task(&task_dir.join("B0001-T01.json"), &task)?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.contains("## 5. TASK LIST"));
        assert!(content.contains("| B0001-T01 | T1 | COMPLETED |"));
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_with_footer() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Title".to_string(),
                file: "S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;
        std::fs::write(project_root.join("S0001.md"), "# S0001")?;

        let blueprint_path = project_root.join("forge/registry/blueprints/B0001/blueprint.md");
        std::fs::create_dir_all(blueprint_path.parent().unwrap())?;
        std::fs::write(
            &blueprint_path,
            "# B0001\n\n## 5. TASK LIST\nOld list\n\n## 6. FOOTER\nSome footer",
        )?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.contains("## 5. TASK LIST"));
        assert!(content.contains("## 6. FOOTER"));
        assert!(content.contains("Some footer"));
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_manifest_missing() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Title".to_string(),
                file: "S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;
        std::fs::write(project_root.join("S0001.md"), "# S0001")?;

        // Blueprint manifest.json is missing, but blueprint.md exists
        let blueprint_md_path = project_root.join("forge/registry/blueprints/B0001/blueprint.md");
        std::fs::create_dir_all(blueprint_md_path.parent().unwrap())?;
        std::fs::write(&blueprint_md_path, "# B0001")?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        let content = std::fs::read_to_string(&blueprint_md_path)?;
        assert!(content.contains("Status: DRAFT"));
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_no_header() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Title".to_string(),
                file: "S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;
        std::fs::write(project_root.join("S0001.md"), "# S0001")?;

        let blueprint_path = project_root.join("forge/registry/blueprints/B0001/blueprint.md");
        std::fs::create_dir_all(blueprint_path.parent().unwrap())?;
        std::fs::write(&blueprint_path, "Just some text, no header")?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.starts_with("Status: DRAFT\n\nJust some text"));
        Ok(())
    }

    #[test]
    fn test_sync_existing_status() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_path = project_root.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Title".to_string(),
                file: "S0001.md".to_string(),
                blueprint: None,
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;

        let spec_path = project_root.join("S0001.md");
        std::fs::write(&spec_path, "# S0001\n\nStatus: DRAFT\n\nContent")?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        let content = std::fs::read_to_string(&spec_path)?;
        assert!(content.contains("Status: DRAFT"));
        Ok(())
    }

    #[test]
    fn test_sync_specification_update_existing_status() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let spec_path = project_root.join("S1.md");
        std::fs::write(&spec_path, "# Title\n\nStatus: OLD\n\nBody")?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_specification("S1.md", "NEW", &mut report)?;

        let content = std::fs::read_to_string(&spec_path)?;
        assert!(content.contains("Status: NEW"));
        assert!(!content.contains("Status: OLD"));
        Ok(())
    }

    #[test]
    fn test_sync_specification_empty_file() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let spec_path = project_root.join("S1.md");
        std::fs::write(&spec_path, "")?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_specification("S1.md", "DRAFT", &mut report)?;

        let content = std::fs::read_to_string(&spec_path)?;
        assert_eq!(content, "Status: DRAFT\n");
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_no_tasks_dir() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
        std::fs::create_dir_all(&blueprint_dir)?;
        let blueprint_path = blueprint_dir.join("blueprint.md");
        std::fs::write(&blueprint_path, "# B1")?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_blueprint("B1", "APPROVED", &mut report)?;

        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.contains("Status: APPROVED"));
        assert!(content.contains("## 5. TASK LIST"));
        Ok(())
    }

    #[test]
    fn test_sync_write_back_manifest_missing_blueprint() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir)?;
        let manifest_path = manifest_dir.join("manifest.json");

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                title: "T".to_string(),
                file: "S1.md".to_string(),
                blueprint: Some("B_MISSING".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;
        std::fs::write(project_root.join("S1.md"), "# S1")?;

        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;
        // Should succeed even if forge/registry/blueprints/B_MISSING/manifest.json is missing
        Ok(())
    }

    #[test]
    fn test_sync_specification_with_empty_line_after_header() -> anyhow::Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let spec_path = project_root.join("S1.md");
        std::fs::write(&spec_path, "# Title\n\nContent")?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_specification("S1.md", "DRAFT", &mut report)?;

        let content = std::fs::read_to_string(&spec_path)?;
        assert_eq!(content, "# Title\n\nStatus: DRAFT\nContent\n");
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_no_tasks_dir_explicit() -> anyhow::Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
        std::fs::create_dir_all(&blueprint_dir)?;
        let blueprint_path = blueprint_dir.join("blueprint.md");
        std::fs::write(&blueprint_path, "# B1")?;

        let sync_tool = SyncTool::new(project_root);
        // Ensure tasks_dir does NOT exist
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_blueprint("B1", "APPROVED", &mut report)?;

        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.contains("Status: APPROVED"));
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_update_existing_status() -> anyhow::Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
        std::fs::create_dir_all(&blueprint_dir)?;
        let blueprint_path = blueprint_dir.join("blueprint.md");
        std::fs::write(
            &blueprint_path,
            "# B1\n\nStatus: OLD\n\n## 5. TASK LIST\n...",
        )?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_blueprint("B1", "NEW", &mut report)?;

        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.contains("Status: NEW"));
        assert!(!content.contains("Status: OLD"));
        Ok(())
    }

    #[test]
    fn test_sync_specification_invalid_ears_warning() {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let spec_path = project_root.join("S0001_test.md");
        let content = "# Test\n\n## 2. FUNCTIONAL REQUIREMENTS\n* THE SYSTEM SHALL BE BROKEN (Invalid EARS)\n\n## Status\nStatus: Pending\n";
        std::fs::write(&spec_path, content).unwrap();

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        // This should trigger the warning print but not fail
        sync_tool
            .sync_specification("S0001_test.md", "Verified", &mut report)
            .unwrap();
        assert!(!report.is_empty());
    }

    #[test]
    fn test_sync_blueprint_invalid_ears_warning() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir)?;

        // 1. Task with invalid EARS
        let task = Task {
            id: "T1".to_string(),
            ears_requirements: vec!["THE SYSTEM SHALL FAIL".to_string()],
            ..Default::default()
        };
        write_task(&tasks_dir.join("T1.json"), &task)?;

        // 2. Blueprint with invalid EARS
        let blueprint_path = blueprint_dir.join("blueprint.md");
        std::fs::write(
            &blueprint_path,
            "# B1\n\n## 2. TECHNICAL DESIGN\n* THE SYSTEM SHALL ALSO FAIL",
        )?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        sync_tool.sync_blueprint("B1", "READY", &mut report)?;
        assert_eq!(report.ears_warnings.len(), 1);
        Ok(())
    }

    #[test]
    fn test_sync_all_with_ears_warnings() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        // Setup manifest with a spec that has invalid EARS
        let manifest_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir)?;

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "1".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                title: "Test Spec".to_string(),
                file: "spec.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Draft),
            }],
            ..Default::default()
        };
        write_manifest(&manifest_dir.join("manifest.json"), &manifest)?;

        // Create spec file with invalid EARS requirement
        std::fs::write(
            project_root.join("spec.md"),
            "# Test\n\nStatus: Draft\n\n* THE SYSTEM SHALL BE BROKEN\n",
        )?;

        // sync() should succeed and print EARS warnings (covers L56-61)
        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;
        Ok(())
    }

    #[test]
    fn test_sync_prunes_archives() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        // 1. Setup Manifest with Retention Policy
        let manifest_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir)?;
        let manifest_path = manifest_dir.join("manifest.json");

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            config: crate::registry::FacilityConfig {
                retention: Some(crate::registry::RetentionPolicy {
                    archive_retention_days: 10,
                }),
                ..Default::default()
            },
            specifications: vec![],
            ..Default::default()
        };
        write_manifest(&manifest_path, &manifest)?;

        // 2. Create an old archive log
        let audit_dir = project_root.join("archives/B0001/audit");
        std::fs::create_dir_all(&audit_dir)?;
        let old_log = audit_dir.join("old.log");
        std::fs::write(&old_log, "old content")?;

        // Set mtime to 20 days ago
        let status = std::process::Command::new("touch")
            .arg("-t")
            .arg("202001010000") // Very old date
            .arg(&old_log)
            .status()?;
        assert!(status.success());

        // 3. Run Sync
        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;

        // 4. Verify old log is gone
        assert!(!old_log.exists(), "Old log should be pruned during sync");

        Ok(())
    }

    #[test]
    fn test_sync_all_with_bdd_warnings() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();

        let manifest_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir)?;

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "1".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S1".to_string(),
                title: "Test Spec".to_string(),
                file: "spec.md".to_string(),
                blueprint: None,
                status: Some(BlueprintStatus::Draft),
            }],
            ..Default::default()
        };
        write_manifest(&manifest_dir.join("manifest.json"), &manifest)?;

        // Create spec file with invalid BDD scenario (missing WHEN/THEN)
        std::fs::write(
            project_root.join("spec.md"),
            "# Test\n\nStatus: Draft\n\n## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n* GIVEN a scenario without when/then\n",
        )?;

        // sync() should succeed and print BDD warnings (covers L63-68)
        let sync_tool = SyncTool::new(project_root);
        sync_tool.sync()?;
        Ok(())
    }

    #[test]
    fn test_sync_blueprint_no_tasks_dir_logic() -> Result<()> {
        let sandbox = Sandbox::new();
        let project_root = sandbox.path();
        let blueprint_dir = project_root.join("forge/registry/blueprints/B1");
        std::fs::create_dir_all(&blueprint_dir)?;
        let blueprint_path = blueprint_dir.join("blueprint.md");
        std::fs::write(&blueprint_path, "# B1")?;

        let sync_tool = SyncTool::new(project_root);
        let mut report = crate::validator::ValidationReport::default();
        // tasks_dir does not exist
        sync_tool.sync_blueprint("B1", "APPROVED", &mut report)?;
        
        let content = std::fs::read_to_string(&blueprint_path)?;
        assert!(content.contains("Status: APPROVED"));
        Ok(())
    }
}
