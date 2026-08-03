pub mod blueprint;
pub mod specification;

#[cfg(test)]
mod tests;

use crate::registry::read_manifest;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

pub use crate::pure::referential_integrity::Inconsistency;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SyncReport {
    pub inconsistencies: Vec<Inconsistency>,
    pub ears_warnings: Vec<String>,
}

pub struct BlueprintSyncResult {
    pub is_missing: bool,
    pub task_entries: Vec<crate::registry::manifest::TaskEntry>,
    pub inconsistencies: Vec<Inconsistency>,
}

impl SyncReport {
    pub fn is_empty(&self) -> bool {
        self.inconsistencies.is_empty() && self.ears_warnings.is_empty()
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
    pub fn new<P: AsRef<Path>>(search_path: P) -> Self {
        let root = crate::workspace::WorkspaceManager::find_forge_root_from(&search_path)
            .unwrap_or_else(|| search_path.as_ref().to_path_buf());
        Self { project_root: root }
    }

    pub fn sync(&self) -> Result<SyncReport> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = match read_manifest(&manifest_path, None) {
            Ok(m) => m,
            Err(e) => {
                let mut report = SyncReport::default();
                report
                    .inconsistencies
                    .push(Inconsistency::CorruptedManifest {
                        error: e.to_string(),
                    });
                return Ok(report);
            }
        };

        let mut report = SyncReport::default();
        let mut global_val_report = crate::validator::ValidationReport::default();

        // 0. Vision Audit
        let vision_inconsistencies = self.sync_vision(&mut global_val_report);
        report.inconsistencies.extend(vision_inconsistencies);

        let mut all_discovered_tasks = std::collections::HashMap::new();

        // 1. Structural Audit (Specifications and Blueprints)
        for spec in &manifest.specifications {
            if let Some(inc) = self.sync_specification(&spec.id, &mut global_val_report) {
                report.inconsistencies.push(inc);
            }

            for blueprint in &spec.blueprints {
                let sync_res =
                    self.sync_blueprint(&spec.id, &blueprint.id, &mut global_val_report, &manifest);

                if sync_res.is_missing {
                    let inc = Inconsistency::MissingBlueprint {
                        specification_id: spec.id.clone(),
                        blueprint_id: blueprint.id.clone(),
                    };
                    report.inconsistencies.push(inc);
                }

                report.inconsistencies.extend(sync_res.inconsistencies);

                // Collect into global map for cross-blueprint dependency audit
                for task_entry in &sync_res.task_entries {
                    let global_id = format!("{}-{}-{}", spec.id, blueprint.id, task_entry.id);
                    all_discovered_tasks.insert(global_id, task_entry.clone());
                }

                // Check for task ledger inconsistencies
                let manifest_task_ids: Vec<String> =
                    blueprint.tasks.iter().map(|t| t.id.clone()).collect();

                // Tasks in manifest but not on disk
                for task_id in &manifest_task_ids {
                    if !sync_res.task_entries.iter().any(|t| t.id == *task_id) {
                        let inc = Inconsistency::MissingTask {
                            specification_id: spec.id.clone(),
                            blueprint_id: blueprint.id.clone(),
                            task_id: task_id.clone(),
                        };
                        report.inconsistencies.push(inc);
                    }
                }

                // Tasks on disk but not in manifest
                for task_entry in &sync_res.task_entries {
                    if !manifest_task_ids.contains(&task_entry.id) {
                        let inc = Inconsistency::UntrackedTask {
                            specification_id: spec.id.clone(),
                            blueprint_id: blueprint.id.clone(),
                            task_id: task_entry.id.clone(),
                        };
                        report.inconsistencies.push(inc);
                    }
                }
            }
        }

        // 2. Cross-Blueprint Referential Integrity Audit
        report.inconsistencies.extend(
            crate::pure::referential_integrity::find_referential_integrity_issues(
                &manifest,
                &all_discovered_tasks,
            ),
        );

        report.ears_warnings = global_val_report.ears_warnings;

        Ok(report)
    }

    pub fn sync_vision(
        &self,
        report: &mut crate::validator::ValidationReport,
    ) -> Vec<Inconsistency> {
        let vision_path = self.project_root.join("forge/registry/vision.md");
        if !vision_path.exists() {
            return vec![Inconsistency::MissingVision];
        }

        match crate::validator::SpecificationValidator::validate_markdown(
            &vision_path,
            false,
            &self.project_root,
        ) {
            Ok(val_report) => {
                report.append(val_report);
                Vec::new()
            }
            Err(e) => {
                vec![Inconsistency::CorruptedVision {
                    error: e.to_string(),
                }]
            }
        }
    }
}
