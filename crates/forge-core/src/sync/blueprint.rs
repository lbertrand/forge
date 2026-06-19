use crate::registry::manifest::TaskEntry;
use crate::sync::{BlueprintSyncResult, Inconsistency, SyncTool};
use crate::validator::{SpecificationValidator, ValidationReport};

impl SyncTool {
    pub fn sync_blueprint(
        &self,
        specification_id: &str,
        blueprint_id: &str,
        report: &mut ValidationReport,
        manifest: &crate::registry::Manifest,
    ) -> BlueprintSyncResult {
        let blueprint_dir = self
            .project_root
            .join("forge/registry/specifications")
            .join(specification_id)
            .join("blueprints")
            .join(blueprint_id);

        let blueprint_path = blueprint_dir.join("blueprint.md");

        let mut inconsistencies = Vec::new();

        // Semantic Validation (Design Doc)
        if !blueprint_path.exists() {
            return BlueprintSyncResult {
                is_missing: true,
                task_entries: Vec::new(),
                inconsistencies: Vec::new(),
            };
        }

        match SpecificationValidator::validate_markdown(&blueprint_path, true, &self.project_root) {
            Ok(val_report) => report.append(val_report),
            Err(e) => {
                inconsistencies.push(Inconsistency::CorruptedBlueprint {
                    specification_id: specification_id.to_string(),
                    blueprint_id: blueprint_id.to_string(),
                    error: e.to_string(),
                });
            }
        }

        let tasks_dir = blueprint_dir.join("tasks");
        let mut task_entries = Vec::new();

        if tasks_dir.exists() && !tasks_dir.is_dir() {
            inconsistencies.push(Inconsistency::CorruptedBlueprint {
                specification_id: specification_id.to_string(),
                blueprint_id: blueprint_id.to_string(),
                error: "'tasks' path exists but is not a directory".to_string(),
            });
        } else if tasks_dir.is_dir() {
            let mut task_map = std::collections::HashMap::new();

            match std::fs::read_dir(tasks_dir) {
                Ok(entries) => {
                    for entry in entries {
                        match entry {
                            Ok(entry) => {
                                let path = entry.path();
                                let ext = path.extension().and_then(|s| s.to_str());
                                if ext == Some("md") {
                                    let file_stem = path
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("unknown");
                                    match crate::registry::read_task_ext(&path, Some(manifest)) {
                                        Ok(task) => {
                                            // Technical Validation (Task Record)
                                            match SpecificationValidator::validate_task(
                                                &task,
                                                &path,
                                                &self.project_root,
                                            ) {
                                                Ok(task_report) => report.append(task_report),
                                                Err(e) => {
                                                    inconsistencies.push(
                                                        Inconsistency::CorruptedTask {
                                                            specification_id: specification_id
                                                                .to_string(),
                                                            blueprint_id: blueprint_id.to_string(),
                                                            task_id: file_stem.to_string(),
                                                            error: format!(
                                                                "Validation failed: {}",
                                                                e
                                                            ),
                                                        },
                                                    );
                                                }
                                            }

                                            let global_id = format!(
                                                "{}-{}-{}",
                                                specification_id, blueprint_id, task.id
                                            );
                                            let (computed_status, computed_phase) = {
                                                let mut found = None;
                                                for spec in &manifest.specifications {
                                                    if spec.id == specification_id {
                                                        for bp in &spec.blueprints {
                                                            if bp.id == blueprint_id {
                                                                for t in &bp.tasks {
                                                                    if t.id == task.id {
                                                                        found = Some((
                                                                            t.computed_status,
                                                                            t.computed_phase,
                                                                        ));
                                                                        break;
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                found.unwrap_or_else(|| {
                                                    crate::registry::get_task_status_and_phase_ext(
                                                        &path,
                                                        &global_id,
                                                        Some(manifest),
                                                    )
                                                })
                                            };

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
                                                    ..Default::default()
                                                },
                                            );
                                        }
                                        Err(e) => {
                                            inconsistencies.push(Inconsistency::CorruptedTask {
                                                specification_id: specification_id.to_string(),
                                                blueprint_id: blueprint_id.to_string(),
                                                task_id: file_stem.to_string(),
                                                error: e.to_string(),
                                            });
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                inconsistencies.push(Inconsistency::CorruptedBlueprint {
                                    specification_id: specification_id.to_string(),
                                    blueprint_id: blueprint_id.to_string(),
                                    error: format!("Failed to read directory entry: {}", e),
                                });
                            }
                        }
                    }
                }
                Err(e) => {
                    inconsistencies.push(Inconsistency::CorruptedBlueprint {
                        specification_id: specification_id.to_string(),
                        blueprint_id: blueprint_id.to_string(),
                        error: format!("Failed to read tasks directory: {}", e),
                    });
                }
            }
            task_entries = task_map.into_values().collect();
            task_entries.sort_by(|a, b| a.id.cmp(&b.id));
        }

        BlueprintSyncResult {
            is_missing: false,
            task_entries,
            inconsistencies,
        }
    }
}
