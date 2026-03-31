use crate::pure::graph_solver::StatusEngine;
use crate::registry;
use crate::sync::SyncTool;
use crate::validator::{SpecificationValidator, ValidationReport};
use anyhow::Result;

impl SyncTool {
    pub fn sync_blueprint(
        &self,
        blueprint_id: &str,
        _status: &str,
        report: &mut ValidationReport,
    ) -> Result<bool> {
        let blueprint_dir = self
            .project_root
            .join(format!("forge/registry/blueprints/{}", blueprint_id));
        let blueprint_path = blueprint_dir.join("blueprint.md");
        if !blueprint_path.exists() {
            return Ok(false);
        }

        let tasks_dir = blueprint_dir.join("tasks");
        let mut task_map = std::collections::HashMap::new();
        if tasks_dir.exists() {
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                let ext = path.extension().and_then(|s| s.to_str());
                if ext == Some("json") || ext == Some("toon") {
                    if let Some(file_stem) = path.file_stem().and_then(|s| s.to_str()) {
                        let is_toon = ext == Some("toon");
                        if is_toon || !task_map.contains_key(file_stem) {
                            if let Ok(task) = registry::read_task(&path) {
                                // Task Validation
                                let task_report =
                                    SpecificationValidator::validate_task(&task, &path, &self.project_root)?;
                                report.append(task_report);

                                task_map.insert(file_stem.to_string(), task);
                            }
                        }
                    }
                }
            }
        }
        let mut tasks: Vec<registry::Task> = task_map.into_values().collect();
        tasks.sort_by(|a, b| a.id.cmp(&b.id));

        // Markdown Validation
        let val_report =
            SpecificationValidator::validate_markdown(&blueprint_path, true, &self.project_root)?;
        report.append(val_report);

        let content = std::fs::read_to_string(&blueprint_path)?;

        // We only patch the task list table, not the Status: line.
        let new_content = StatusEngine::patch_blueprint_task_list(&content, &tasks);

        if new_content != content {
            std::fs::write(&blueprint_path, new_content)?;
            return Ok(true);
        }

        Ok(false)
    }
}
