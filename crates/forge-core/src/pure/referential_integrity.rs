use crate::registry::manifest::{Manifest, TaskEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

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

/// Cross-blueprint referential-integrity audit: verifies that every discovered task's
/// dependencies and blocks resolve to a real, locally-scoped sibling task within the
/// same Specification/Blueprint. Operates purely on already-loaded manifest/task data —
/// no filesystem access.
pub fn find_referential_integrity_issues(
    manifest: &Manifest,
    all_discovered_tasks: &HashMap<String, TaskEntry>,
) -> Vec<Inconsistency> {
    let mut inconsistencies = Vec::new();

    for spec in &manifest.specifications {
        for blueprint in &spec.blueprints {
            for task_entry in &blueprint.tasks {
                let global_id = format!("{}-{}-{}", spec.id, blueprint.id, task_entry.id);

                if let Some(task) = all_discovered_tasks.get(&global_id) {
                    // 1. Check dependencies (must be local to the blueprint)
                    for dep_id in &task.depends_on {
                        let local_global_id = format!("{}-{}-{}", spec.id, blueprint.id, dep_id);
                        let found = !dep_id.contains('-')
                            && all_discovered_tasks.contains_key(&local_global_id);

                        if !found {
                            inconsistencies.push(Inconsistency::DanglingDependency {
                                task_id: global_id.clone(),
                                dep_id: dep_id.clone(),
                            });
                        }
                    }
                    // 2. Check blocks (must be local to the blueprint and check for self-reference)
                    for blocked_id in &task.blocks {
                        if blocked_id == &task.id || blocked_id == &global_id {
                            inconsistencies.push(Inconsistency::SelfReference {
                                task_id: global_id.clone(),
                            });
                        }

                        let local_global_id =
                            format!("{}-{}-{}", spec.id, blueprint.id, blocked_id);
                        let found = !blocked_id.contains('-')
                            && all_discovered_tasks.contains_key(&local_global_id);

                        if !found {
                            inconsistencies.push(Inconsistency::DanglingBlock {
                                task_id: global_id.clone(),
                                blocked_id: blocked_id.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    inconsistencies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::manifest::{BlueprintEntry, SpecificationEntry};

    fn task_entry(id: &str, depends_on: Vec<&str>, blocks: Vec<&str>) -> TaskEntry {
        TaskEntry {
            id: id.to_string(),
            depends_on: depends_on.into_iter().map(String::from).collect(),
            blocks: blocks.into_iter().map(String::from).collect(),
            ..Default::default()
        }
    }

    fn manifest_with(spec_id: &str, bp_id: &str, tasks: Vec<TaskEntry>) -> Manifest {
        let mut manifest = Manifest::default();
        manifest.specifications.push(SpecificationEntry {
            id: spec_id.to_string(),
            blueprints: vec![BlueprintEntry {
                id: bp_id.to_string(),
                tasks,
                ..Default::default()
            }],
            ..Default::default()
        });
        manifest
    }

    #[test]
    fn should_report_no_issues_when_all_dependencies_and_blocks_resolve() {
        let t1 = task_entry("T01", vec![], vec!["T02"]);
        let t2 = task_entry("T02", vec!["T01"], vec![]);
        let manifest = manifest_with("S0001", "B001", vec![t1.clone(), t2.clone()]);

        let mut all_tasks = HashMap::new();
        all_tasks.insert("S0001-B001-T01".to_string(), t1);
        all_tasks.insert("S0001-B001-T02".to_string(), t2);

        let issues = find_referential_integrity_issues(&manifest, &all_tasks);
        assert!(issues.is_empty());
    }

    #[test]
    fn should_report_dangling_dependency_when_dependency_is_missing() {
        let t1 = task_entry("T01", vec!["MISSING"], vec![]);
        let manifest = manifest_with("S0001", "B001", vec![t1.clone()]);

        let mut all_tasks = HashMap::new();
        all_tasks.insert("S0001-B001-T01".to_string(), t1);

        let issues = find_referential_integrity_issues(&manifest, &all_tasks);
        assert!(matches!(
            issues.as_slice(),
            [Inconsistency::DanglingDependency { .. }]
        ));
    }

    #[test]
    fn should_report_self_reference_when_a_task_blocks_itself() {
        let t1 = task_entry("T01", vec![], vec!["T01"]);
        let manifest = manifest_with("S0001", "B001", vec![t1.clone()]);

        let mut all_tasks = HashMap::new();
        all_tasks.insert("S0001-B001-T01".to_string(), t1);

        let issues = find_referential_integrity_issues(&manifest, &all_tasks);
        assert!(
            issues
                .iter()
                .any(|i| matches!(i, Inconsistency::SelfReference { .. }))
        );
    }

    #[test]
    fn should_report_dangling_block_when_blocked_task_is_missing() {
        let t1 = task_entry("T01", vec![], vec!["MISSING"]);
        let manifest = manifest_with("S0001", "B001", vec![t1.clone()]);

        let mut all_tasks = HashMap::new();
        all_tasks.insert("S0001-B001-T01".to_string(), t1);

        let issues = find_referential_integrity_issues(&manifest, &all_tasks);
        assert!(matches!(
            issues.as_slice(),
            [Inconsistency::DanglingBlock { .. }]
        ));
    }

    #[test]
    fn should_ignore_tasks_not_present_in_the_discovered_map() {
        let t1 = task_entry("T01", vec![], vec![]);
        let manifest = manifest_with("S0001", "B001", vec![t1]);

        // Task deliberately not inserted into all_discovered_tasks (e.g. failed to parse on disk).
        let all_tasks = HashMap::new();

        let issues = find_referential_integrity_issues(&manifest, &all_tasks);
        assert!(issues.is_empty());
    }
}
