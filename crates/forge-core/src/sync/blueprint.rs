use anyhow::Result;
use crate::sync::SyncTool;
use crate::validator::{ValidationReport, SpecificationValidator};
use crate::pure::graph_solver::StatusEngine;
use crate::registry;

impl SyncTool {
    pub fn sync_blueprint(
        &self,
        blueprint_id: &str,
        status: &str,
        report: &mut ValidationReport,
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
                    let task = registry::read_task(&path)?;

                    // Task Validation
                    let task_report = SpecificationValidator::validate_task(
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
        let val_report = SpecificationValidator::validate_markdown(
            &blueprint_path,
            true,
            &self.project_root,
        )?;
        report.append(val_report);

        let content = std::fs::read_to_string(&blueprint_path)?;
        let new_content = StatusEngine::patch_blueprint_markdown(
            blueprint_id, &content, status, &tasks,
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
