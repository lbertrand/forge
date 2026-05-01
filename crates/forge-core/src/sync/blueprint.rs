use crate::registry::manifest::TaskEntry;
use crate::sync::SyncTool;
use crate::validator::{SpecificationValidator, ValidationReport};
use anyhow::Result;

impl SyncTool {
    pub fn sync_blueprint(
        &self,
        specification_id: &str,
        blueprint_id: &str,
        report: &mut ValidationReport,
    ) -> Result<(bool, Vec<TaskEntry>)> {
        let blueprint_dir = self
            .project_root
            .join("forge/registry/specifications")
            .join(specification_id)
            .join("blueprints")
            .join(blueprint_id);

        let blueprint_path = blueprint_dir.join("blueprint.md");

        // Semantic Validation (Design Doc)
        if !blueprint_path.exists() {
            return Ok((true, Vec::new()));
        }

        let val_report =
            SpecificationValidator::validate_markdown(&blueprint_path, true, &self.project_root)?;
        report.append(val_report);

        let tasks_dir = blueprint_dir.join("tasks");
        let mut task_entries = Vec::new();

        if tasks_dir.is_dir() {
            let mut task_map = std::collections::HashMap::new();
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                let ext = path.extension().and_then(|s| s.to_str());
                if (ext == Some("json") || ext == Some("md"))
                    && let Some(file_stem) = path.file_stem().and_then(|s| s.to_str())
                    && let Ok(task) = crate::registry::read_task(&path)
                {
                    // Technical Validation (Task Record)
                    let task_report =
                        SpecificationValidator::validate_task(&task, &path, &self.project_root)?;
                    report.append(task_report);

                    let global_id = format!("{}-{}-{}", specification_id, blueprint_id, task.id);
                    let computed_status = crate::registry::get_task_status(&path, &global_id);
                    let computed_phase = crate::registry::get_task_phase(&path, &global_id);

                    task_map.insert(
                        file_stem.to_string(),
                        TaskEntry {
                            id: task.id.clone(),
                            title: task.title.clone(),
                            status: if computed_status
                                == crate::pure::task_machine::TaskStatus::Completed
                                || computed_status
                                    == crate::pure::task_machine::TaskStatus::Deprecated
                            {
                                computed_status
                            } else {
                                crate::pure::task_machine::TaskStatus::Pending
                            },
                            depends_on: task.depends_on.clone(),
                            blocks: task.blocks.clone(),
                            computed_status,
                            computed_phase,
                        },
                    );
                }
            }
            task_entries = task_map.into_values().collect();
            task_entries.sort_by(|a, b| a.id.cmp(&b.id));
        }

        Ok((false, task_entries))
    }
}
