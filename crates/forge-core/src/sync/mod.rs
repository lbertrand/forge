pub mod blueprint;
pub mod specification;

#[cfg(test)]
mod tests;

use crate::registry::read_manifest;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use console::style;
use std::path::{Path, PathBuf};

pub struct SyncTool {
    pub(crate) project_root: PathBuf,
    workspace: WorkspaceManager,
}

impl SyncTool {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        let root = project_root.as_ref().to_path_buf();
        Self {
            project_root: root.clone(),
            workspace: WorkspaceManager::new(root),
        }
    }

    pub fn sync(&self) -> Result<()> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;

        eprintln!(
            "{}",
            style("Initiating Facility Synchronization Audit...")
                .bold()
                .cyan()
        );

        let mut global_report = crate::validator::ValidationReport::default();
        let mut inconsistencies = 0;

        // 1. Audit Specifications and Blueprints
        for spec in &manifest.specifications {
            // Validates specification design doc
            let _ = self.sync_specification(&spec.id, "DERIVED", &mut global_report)?;

            for blueprint in &spec.blueprints {
                let discovered_tasks =
                    self.sync_blueprint(&spec.id, &blueprint.id, &mut global_report)?;

                // Check for task ledger inconsistencies
                let manifest_task_ids: Vec<String> =
                    blueprint.tasks.iter().map(|t| t.id.clone()).collect();

                // Tasks in manifest but not on disk
                for task_id in &manifest_task_ids {
                    if !discovered_tasks.iter().any(|t| t.id == *task_id) {
                        eprintln!(
                            "  {} MISSING: Task {}/{} in manifest but file missing on disk.",
                            style("⚠").red(),
                            blueprint.id,
                            task_id
                        );
                        inconsistencies += 1;
                    }
                }

                // Tasks on disk but not in manifest
                for task_entry in &discovered_tasks {
                    if !manifest_task_ids.contains(&task_entry.id) {
                        eprintln!(
                            "  {} UNTRACKED: Task {}/{} on disk but missing from manifest ledger.",
                            style("⚠").yellow(),
                            blueprint.id,
                            task_entry.id
                        );
                        inconsistencies += 1;
                    }
                }

                // Referential Integrity Audit (RE-2.6)
                let blueprint_dir = self
                    .project_root
                    .join("forge/registry/specifications")
                    .join(&spec.id)
                    .join("blueprints")
                    .join(&blueprint.id);

                for task_entry in &discovered_tasks {
                    let task_path = blueprint_dir
                        .join("tasks")
                        .join(format!("{}.json", task_entry.id));
                    if let Ok(task) = crate::registry::read_task(&task_path) {
                        // 1. Check dependencies
                        for dep_id in &task.depends_on {
                            if !discovered_tasks.iter().any(|t| t.id == *dep_id) {
                                eprintln!(
                                    "  {} DANGLING DEPENDENCY: Task {} depends on non-existent task {}.",
                                    style("⚠").red(),
                                    task.id,
                                    dep_id
                                );
                                inconsistencies += 1;
                            }
                        }
                        // 2. Check blocks (Self-reference)
                        for blocked_id in &task.blocks {
                            if blocked_id == &task.id {
                                eprintln!(
                                    "  {} SELF-REFERENCE: Task {} attempts to block itself.",
                                    style("⚠").red(),
                                    task.id
                                );
                                inconsistencies += 1;
                            }
                            if !discovered_tasks.iter().any(|t| t.id == *blocked_id) {
                                eprintln!(
                                    "  {} DANGLING BLOCK: Task {} attempts to block non-existent task {}.",
                                    style("⚠").red(),
                                    task.id,
                                    blocked_id
                                );
                                inconsistencies += 1;
                            }
                        }
                    }
                }
            }
        }

        // 2. Report Compliance warnings
        if !global_report.ears_warnings.is_empty() {
            eprintln!(
                "\n{}",
                style("EARS Syntax Compliance Report:").bold().yellow()
            );
            for warning in &global_report.ears_warnings {
                eprintln!("  - {}", warning);
            }
        }

        if inconsistencies > 0 {
            eprintln!(
                "\n{}",
                style(format!(
                    "✖ Audit failed with {} inconsistencies found.",
                    inconsistencies
                ))
                .red()
            );
        } else {
            eprintln!(
                "\n{}",
                style("✔ Registry consistency audit PASSED.").green().dim()
            );
        }

        if !global_report.is_empty() {
            eprintln!();
        }

        Ok(())
    }
}
