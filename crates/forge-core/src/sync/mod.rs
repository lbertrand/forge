pub mod blueprint;
pub mod specification;

#[cfg(test)]
mod tests;

use crate::registry::read_manifest;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SyncReport {
    pub inconsistencies: Vec<Inconsistency>,
    pub ears_warnings: Vec<String>,
}

impl SyncReport {
    pub fn is_empty(&self) -> bool {
        self.inconsistencies.is_empty() && self.ears_warnings.is_empty()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Inconsistency {
    MissingSpecification {
        specification_id: String,
    },
    MissingBlueprint {
        specification_id: String,
        blueprint_id: String,
    },
    MissingTask {
        specification_id: String,
        blueprint_id: String,
        task_id: String,
    },
    UntrackedTask {
        specification_id: String,
        blueprint_id: String,
        task_id: String,
    },
    DanglingDependency {
        task_id: String,
        dep_id: String,
    },
    SelfReference {
        task_id: String,
    },
    DanglingBlock {
        task_id: String,
        blocked_id: String,
    },
}

impl fmt::Display for Inconsistency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Inconsistency::MissingSpecification { specification_id } => write!(
                f,
                "MISSING_FILE: Specification {} design doc missing on disk.",
                specification_id
            ),
            Inconsistency::MissingBlueprint {
                specification_id,
                blueprint_id,
            } => write!(
                f,
                "MISSING_FILE: Blueprint {}/{} design doc missing on disk.",
                specification_id, blueprint_id
            ),
            Inconsistency::MissingTask {
                specification_id,
                blueprint_id,
                task_id,
            } => write!(
                f,
                "MISSING_FILE: Task {}/{}/{} in manifest but missing on disk.",
                specification_id, blueprint_id, task_id
            ),
            Inconsistency::UntrackedTask {
                specification_id,
                blueprint_id,
                task_id,
            } => write!(
                f,
                "UNTRACKED: Task {}/{}/{} on disk but missing from manifest ledger.",
                specification_id, blueprint_id, task_id
            ),
            Inconsistency::DanglingDependency { task_id, dep_id } => write!(
                f,
                "DANGLING_REFERENCE: Task {} depends on non-existent task {}.",
                task_id, dep_id
            ),
            Inconsistency::SelfReference { task_id } => {
                write!(
                    f,
                    "SELF_REFERENCE: Task {} attempts to block itself.",
                    task_id
                )
            }
            Inconsistency::DanglingBlock {
                task_id,
                blocked_id,
            } => write!(
                f,
                "DANGLING_REFERENCE: Task {} attempts to block non-existent task {}.",
                task_id, blocked_id
            ),
        }
    }
}

impl fmt::Display for SyncReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Initiating Facility Synchronization Audit...")?;

        if self.inconsistencies.is_empty() && self.ears_warnings.is_empty() {
            write!(f, "\n✔ Registry consistency audit PASSED.")?;
            return Ok(());
        }

        for inc in &self.inconsistencies {
            writeln!(f, "  ⚠ {}", inc)?;
        }

        if !self.ears_warnings.is_empty() {
            writeln!(f, "\nEARS Syntax Compliance Report:")?;
            for warning in &self.ears_warnings {
                writeln!(f, "  - {}", warning)?;
            }
        }

        if !self.inconsistencies.is_empty() {
            write!(
                f,
                "\n✖ Audit failed with {} inconsistencies found.",
                self.inconsistencies.len()
            )?;
        }

        Ok(())
    }
}

pub struct SyncTool {
    pub(crate) project_root: PathBuf,
}

impl SyncTool {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        let root = project_root.as_ref().to_path_buf();
        Self { project_root: root }
    }

    pub fn sync(&self) -> Result<SyncReport> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;

        let mut report = SyncReport::default();
        let mut global_val_report = crate::validator::ValidationReport::default();

        let mut all_discovered_tasks = std::collections::HashMap::new();

        // 1. Structural Audit (Specifications and Blueprints)
        for spec in &manifest.specifications {
            if let Ok(true) = self.sync_specification(&spec.id, "DERIVED", &mut global_val_report) {
                report
                    .inconsistencies
                    .push(Inconsistency::MissingSpecification {
                        specification_id: spec.id.clone(),
                    });
            }

            for blueprint in &spec.blueprints {
                let result = self.sync_blueprint(&spec.id, &blueprint.id, &mut global_val_report);
                let (is_missing, discovered_tasks) = match result {
                    Ok(res) => res,
                    Err(_) => {
                        // This would be for actual IO errors or validation hard failures
                        continue;
                    }
                };

                if is_missing {
                    report
                        .inconsistencies
                        .push(Inconsistency::MissingBlueprint {
                            specification_id: spec.id.clone(),
                            blueprint_id: blueprint.id.clone(),
                        });
                }

                // Collect into global map for cross-blueprint dependency audit
                for task_entry in &discovered_tasks {
                    all_discovered_tasks.insert(task_entry.id.clone(), task_entry.clone());
                }

                // Check for task ledger inconsistencies
                let manifest_task_ids: Vec<String> =
                    blueprint.tasks.iter().map(|t| t.id.clone()).collect();

                // Tasks in manifest but not on disk
                for task_id in &manifest_task_ids {
                    if !discovered_tasks.iter().any(|t| t.id == *task_id) {
                        report.inconsistencies.push(Inconsistency::MissingTask {
                            specification_id: spec.id.clone(),
                            blueprint_id: blueprint.id.clone(),
                            task_id: task_id.clone(),
                        });
                    }
                }

                // Tasks on disk but not in manifest
                for task_entry in &discovered_tasks {
                    if !manifest_task_ids.contains(&task_entry.id) {
                        report.inconsistencies.push(Inconsistency::UntrackedTask {
                            specification_id: spec.id.clone(),
                            blueprint_id: blueprint.id.clone(),
                            task_id: task_entry.id.clone(),
                        });
                    }
                }
            }
        }

        // 2. Cross-Blueprint Referential Integrity Audit
        for spec in &manifest.specifications {
            for blueprint in &spec.blueprints {
                let blueprint_dir = self
                    .project_root
                    .join("forge/registry/specifications")
                    .join(&spec.id)
                    .join("blueprints")
                    .join(&blueprint.id);

                for task_entry in &blueprint.tasks {
                    let md_path = blueprint_dir
                        .join("tasks")
                        .join(format!("{}.md", task_entry.id));
                    let json_path = blueprint_dir
                        .join("tasks")
                        .join(format!("{}.json", task_entry.id));

                    let task_path = if md_path.exists() {
                        Some(md_path)
                    } else if json_path.exists() {
                        Some(json_path)
                    } else {
                        None
                    };

                    if let Some(path) = task_path
                        && let Ok(task) = crate::registry::read_task(&path)
                    {
                        // 1. Check dependencies against ALL discovered tasks
                        for dep_id in &task.depends_on {
                            if !all_discovered_tasks.contains_key(dep_id) {
                                report
                                    .inconsistencies
                                    .push(Inconsistency::DanglingDependency {
                                        task_id: task.id.clone(),
                                        dep_id: dep_id.clone(),
                                    });
                            }
                        }
                        // 2. Check blocks (Self-reference)
                        for blocked_id in &task.blocks {
                            if blocked_id == &task.id {
                                report.inconsistencies.push(Inconsistency::SelfReference {
                                    task_id: task.id.clone(),
                                });
                            }
                            if !all_discovered_tasks.contains_key(blocked_id) {
                                report.inconsistencies.push(Inconsistency::DanglingBlock {
                                    task_id: task.id.clone(),
                                    blocked_id: blocked_id.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }

        report.ears_warnings = global_val_report.ears_warnings;

        Ok(report)
    }
}
