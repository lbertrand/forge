pub mod blueprint;
pub mod specification;

#[cfg(test)]
mod tests;

use crate::registry::read_manifest;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub struct SyncTool {
    pub(crate) project_root: PathBuf,
}

impl SyncTool {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        let root = project_root.as_ref().to_path_buf();
        Self {
            project_root: root,
        }
    }

    pub fn sync(&self) -> Result<String> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;

        let mut report_out = String::new();
        report_out.push_str("Initiating Facility Synchronization Audit...\n");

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
                        report_out.push_str(&format!(
                            "  ⚠ MISSING: Task {}/{} in manifest but file missing on disk.\n",
                            blueprint.id, task_id
                        ));
                        inconsistencies += 1;
                    }
                }

                // Tasks on disk but not in manifest
                for task_entry in &discovered_tasks {
                    if !manifest_task_ids.contains(&task_entry.id) {
                        report_out.push_str(&format!(
                            "  ⚠ UNTRACKED: Task {}/{} on disk but missing from manifest ledger.\n",
                            blueprint.id, task_entry.id
                        ));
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
                                report_out.push_str(&format!(
                                    "  ⚠ DANGLING_REFERENCE: Task {} depends on non-existent task {}.\n",
                                    task.id, dep_id
                                ));
                                inconsistencies += 1;
                            }
                        }
                        // 2. Check blocks (Self-reference)
                        for blocked_id in &task.blocks {
                            if blocked_id == &task.id {
                                report_out.push_str(&format!(
                                    "  ⚠ SELF_REFERENCE: Task {} attempts to block itself.\n",
                                    task.id
                                ));
                                inconsistencies += 1;
                            }
                            if !discovered_tasks.iter().any(|t| t.id == *blocked_id) {
                                report_out.push_str(&format!(
                                    "  ⚠ DANGLING_REFERENCE: Task {} attempts to block non-existent task {}.\n",
                                    task.id, blocked_id
                                ));
                                inconsistencies += 1;
                            }
                        }
                    }
                }
            }
        }

        // 2. Report Compliance warnings
        if !global_report.ears_warnings.is_empty() {
            report_out.push_str("\nEARS Syntax Compliance Report:\n");
            for warning in &global_report.ears_warnings {
                report_out.push_str(&format!("  - {}\n", warning));
            }
        }

        if inconsistencies > 0 {
            report_out.push_str(&format!(
                "\n✖ Audit failed with {} inconsistencies found.\n",
                inconsistencies
            ));
        } else {
            report_out.push_str("\n✔ Registry consistency audit PASSED.\n");
        }

        Ok(report_out)
    }
}
