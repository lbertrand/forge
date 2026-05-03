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

#[derive(Debug, Serialize, Deserialize)]
pub enum Inconsistency {
    MissingVision,
    MissingSpecification {
        specification_id: String,
    },
    CorruptedSpecification {
        specification_id: String,
        error: String,
    },
    MissingBlueprint {
        specification_id: String,
        blueprint_id: String,
    },
    CorruptedBlueprint {
        specification_id: String,
        blueprint_id: String,
        error: String,
    },
    MissingTask {
        specification_id: String,
        blueprint_id: String,
        task_id: String,
    },
    CorruptedTask {
        specification_id: String,
        blueprint_id: String,
        task_id: String,
        error: String,
    },
    CorruptedManifest {
        error: String,
    },
    CorruptedVision {
        error: String,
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
            Inconsistency::MissingVision => write!(
                f,
                "MISSING_FILE: Product Vision (vision.md) missing on disk."
            ),
            Inconsistency::MissingSpecification { specification_id } => write!(
                f,
                "MISSING_FILE: Specification {} design doc missing on disk.",
                specification_id
            ),
            Inconsistency::CorruptedSpecification {
                specification_id,
                error,
            } => write!(
                f,
                "CORRUPTED: Specification {} could not be parsed: {}.",
                specification_id, error
            ),
            Inconsistency::MissingBlueprint {
                specification_id,
                blueprint_id,
            } => write!(
                f,
                "MISSING_FILE: Blueprint {}/{} design doc missing on disk.",
                specification_id, blueprint_id
            ),
            Inconsistency::CorruptedBlueprint {
                specification_id,
                blueprint_id,
                error,
            } => write!(
                f,
                "CORRUPTED: Blueprint {}/{} could not be parsed: {}.",
                specification_id, blueprint_id, error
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
            Inconsistency::CorruptedTask {
                specification_id,
                blueprint_id,
                task_id,
                error,
            } => write!(
                f,
                "CORRUPTED: Task {}/{}/{} could not be parsed: {}.",
                specification_id, blueprint_id, task_id, error
            ),
            Inconsistency::CorruptedManifest { error } => {
                write!(
                    f,
                    "CORRUPTED: manifest.json could not be parsed: {}.",
                    error
                )
            }
            Inconsistency::CorruptedVision { error } => {
                write!(
                    f,
                    "CORRUPTED: Product Vision could not be parsed: {}.",
                    error
                )
            }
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
    pub fn new<P: AsRef<Path>>(search_path: P) -> Self {
        let root = crate::workspace::WorkspaceManager::find_forge_root_from(&search_path)
            .unwrap_or_else(|| search_path.as_ref().to_path_buf());
        Self { project_root: root }
    }

    pub fn sync(&self) -> Result<SyncReport> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = match read_manifest(&manifest_path) {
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
                let sync_res = self.sync_blueprint(&spec.id, &blueprint.id, &mut global_val_report);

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

                    if let Some(path) = task_path {
                        if let Ok(task) = crate::registry::read_task(&path) {
                            let global_id = format!("{}-{}-{}", spec.id, blueprint.id, task.id);

                            // 1. Check dependencies against ALL discovered tasks
                            for dep_id in &task.depends_on {
                                // Support both local Tzz and global Sxxxx-Byyy-Tzz references
                                let mut found = all_discovered_tasks.contains_key(dep_id);

                                if !found && !dep_id.contains('-') {
                                    // 1. Try local blueprint first (Sxxxx-Byyy-Tzz)
                                    let local_global_id =
                                        format!("{}-{}-{}", spec.id, blueprint.id, dep_id);
                                    if all_discovered_tasks.contains_key(&local_global_id) {
                                        found = true;
                                    } else {
                                        // 2. Search across ALL blueprints in the SAME specification (Sxxxx-*-Tzz)
                                        // This allows cross-blueprint dependencies within a spec using just Tzz
                                        // if it's unambiguous.
                                        for other_bp in &spec.blueprints {
                                            if other_bp.id == blueprint.id {
                                                continue;
                                            }
                                            let cross_bp_id =
                                                format!("{}-{}-{}", spec.id, other_bp.id, dep_id);
                                            if all_discovered_tasks.contains_key(&cross_bp_id) {
                                                found = true;
                                                break;
                                            }
                                        }
                                    }
                                }

                                if !found {
                                    let inc = Inconsistency::DanglingDependency {
                                        task_id: global_id.clone(),
                                        dep_id: dep_id.clone(),
                                    };
                                    report.inconsistencies.push(inc);
                                }
                            }
                            // 2. Check blocks (Self-reference)
                            for blocked_id in &task.blocks {
                                if blocked_id == &task.id || blocked_id == &global_id {
                                    let inc = Inconsistency::SelfReference {
                                        task_id: global_id.clone(),
                                    };
                                    report.inconsistencies.push(inc);
                                }

                                let mut found = all_discovered_tasks.contains_key(blocked_id);

                                if !found && !blocked_id.contains('-') {
                                    // 1. Try local blueprint first
                                    let local_global_id =
                                        format!("{}-{}-{}", spec.id, blueprint.id, blocked_id);
                                    if all_discovered_tasks.contains_key(&local_global_id) {
                                        found = true;
                                    } else {
                                        // 2. Search across ALL blueprints in the SAME specification
                                        for other_bp in &spec.blueprints {
                                            if other_bp.id == blueprint.id {
                                                continue;
                                            }
                                            let cross_bp_id = format!(
                                                "{}-{}-{}",
                                                spec.id, other_bp.id, blocked_id
                                            );
                                            if all_discovered_tasks.contains_key(&cross_bp_id) {
                                                found = true;
                                                break;
                                            }
                                        }
                                    }
                                }

                                if !found {
                                    let inc = Inconsistency::DanglingBlock {
                                        task_id: global_id.clone(),
                                        blocked_id: blocked_id.clone(),
                                    };
                                    report.inconsistencies.push(inc);
                                }
                            }
                        }
                    }
                }
            }
        }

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
