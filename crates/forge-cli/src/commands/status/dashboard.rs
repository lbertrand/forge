use anyhow::Result;
use forge_core::pure::model_resolution::{PersonaMatrix, QuotaCache, is_quota_cache_stale};
use forge_core::pure::task_machine::SpecificationStatus;
use forge_core::registry;
use std::path::Path;

pub const DEFAULT_QUOTA_CACHE_TTL_SECS: u64 = 300;

#[derive(Debug, Clone, Default)]
pub struct CachedStatusState {
    pub quota_cache: Option<QuotaCache>,
    pub persona_matrix: PersonaMatrix,
}

#[must_use]
pub fn load_cached_status(runtime_dir: &Path) -> CachedStatusState {
    let quota_cache = QuotaCache::read_from_file(runtime_dir);
    let mut persona_matrix = PersonaMatrix::read_from_file(runtime_dir).unwrap_or_default();
    if persona_matrix.assignments.is_empty()
        && let Some(ref cache) = quota_cache
        && let Some(derived) =
            forge_core::pure::model_resolution::derive_persona_matrix(&[], &cache.quotas)
    {
        let _ = derived.write_to_file(runtime_dir);
        persona_matrix = derived;
    }
    CachedStatusState {
        quota_cache,
        persona_matrix,
    }
}

#[must_use]
pub fn is_status_cache_stale(quota_cache: Option<&QuotaCache>, now_epoch: u64) -> bool {
    match quota_cache {
        Some(cache) => is_quota_cache_stale(cache, now_epoch, DEFAULT_QUOTA_CACHE_TTL_SECS),
        None => true,
    }
}

pub struct DashboardData {
    pub production_focus: Option<registry::SpecificationEntry>,
    pub backlog: Vec<registry::SpecificationEntry>,
    pub strategic: Vec<registry::SpecificationEntry>,
    pub completed: Vec<registry::SpecificationEntry>,
}

pub fn get_dashboard_data(_cwd: &Path, manifest: &registry::Manifest) -> Result<DashboardData> {
    let schedule = manifest.production_schedule.clone().unwrap_or_default();

    let mut active_with_blueprint = Vec::new();
    let mut strategic = Vec::new();
    let mut completed = Vec::new();

    for spec in &manifest.specifications {
        let status = spec.compute_status();

        if status == SpecificationStatus::Verified || status == SpecificationStatus::Deprecated {
            completed.push(spec.clone());
        } else if spec.blueprints.is_empty() {
            strategic.push(spec.clone());
        } else {
            active_with_blueprint.push(spec.clone());
        }
    }

    // Sort active specs by schedule position
    active_with_blueprint.sort_by(|a, b| {
        let pos_a = schedule
            .iter()
            .position(|s| s == &a.id)
            .unwrap_or(usize::MAX);
        let pos_b = schedule
            .iter()
            .position(|s| s == &b.id)
            .unwrap_or(usize::MAX);
        if pos_a != pos_b {
            pos_a.cmp(&pos_b)
        } else {
            a.id.cmp(&b.id)
        }
    });

    // Strategic should be sorted by ID if not in schedule
    strategic.sort_by(|a, b| a.id.cmp(&b.id));

    let (production_focus, backlog) = if !active_with_blueprint.is_empty() {
        let (first, rest) = active_with_blueprint.split_first().unwrap();
        (Some(first.clone()), rest.to_vec())
    } else {
        (None, Vec::new())
    };

    Ok(DashboardData {
        production_focus,
        backlog,
        strategic,
        completed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::pure::model_resolution::{
        ModelQuotaInfo, PersonaMatrix, PersonaModelConfig, QuotaCache,
    };
    use forge_core::pure::task_machine::TaskStatus;
    use forge_core::registry::manifest::TaskEntry;
    use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry};
    use std::fs;
    use tempfile::tempdir;

    mod when_retrieving_dashboard_data {
        use super::*;

        #[test]
        fn should_extract_basic_dashboard_data_correctly() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            let manifest = Manifest {
                project: "Test".to_string(),
                version: "1".to_string(),
                production_schedule: Some(vec!["S2".to_string()]),
                specifications: vec![
                    SpecificationEntry {
                        id: "S1".to_string(),
                        title: "S1".to_string(),
                        blueprints: vec![BlueprintEntry {
                            id: "B1".to_string(),
                            title: "B1".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    SpecificationEntry {
                        id: "S2".to_string(),
                        title: "S2".to_string(),
                        blueprints: vec![BlueprintEntry {
                            id: "B2".to_string(),
                            title: "B2".to_string(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    SpecificationEntry {
                        id: "S3".to_string(),
                        title: "Strategic".to_string(),
                        blueprints: vec![],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            };

            let data = get_dashboard_data(path, &manifest).unwrap();

            assert_eq!(data.production_focus.unwrap().id, "S2");
            assert_eq!(data.backlog.len(), 1);
            assert_eq!(data.backlog[0].id, "S1");
            assert_eq!(data.strategic.len(), 1);
        }

        #[test]
        fn should_extract_complex_dashboard_data_correctly() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            let manifest = Manifest {
                production_schedule: Some(vec!["S1".to_string()]),
                specifications: vec![
                    SpecificationEntry {
                        id: "S1".to_string(),
                        title: "S1".to_string(),
                        blueprints: vec![BlueprintEntry {
                            id: "B1".to_string(),
                            tasks: vec![TaskEntry {
                                id: "T1".to_string(),
                                computed_status: TaskStatus::InProgress,
                                ..Default::default()
                            }],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    SpecificationEntry {
                        id: "S2".to_string(),
                        title: "S2".to_string(),
                        blueprints: vec![BlueprintEntry {
                            id: "B2".to_string(),
                            tasks: vec![TaskEntry {
                                id: "T2".to_string(),
                                computed_status: TaskStatus::Pending,
                                ..Default::default()
                            }],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    SpecificationEntry {
                        id: "S3".to_string(),
                        title: "S3".to_string(),
                        blueprints: vec![BlueprintEntry {
                            id: "B3".to_string(),
                            tasks: vec![TaskEntry {
                                id: "T3".to_string(),
                                computed_status: TaskStatus::Completed,
                                ..Default::default()
                            }],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    SpecificationEntry {
                        id: "S4".to_string(),
                        title: "S4".to_string(),
                        blueprints: vec![BlueprintEntry {
                            id: "B4".to_string(),
                            tasks: vec![TaskEntry {
                                id: "T4".to_string(),
                                computed_status: TaskStatus::Completed,
                                ..Default::default()
                            }],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            };

            let data = get_dashboard_data(path, &manifest).unwrap();

            assert_eq!(data.production_focus.unwrap().id, "S1");
            assert_eq!(data.backlog.len(), 1);
            assert_eq!(data.backlog[0].id, "S2");
            assert_eq!(data.completed.len(), 2);
            assert!(data.completed.iter().any(|s| s.id == "S3"));
            assert!(data.completed.iter().any(|s| s.id == "S4"));
        }

        #[test]
        fn should_load_cached_status_from_disk_and_evaluate_staleness() {
            let temp = tempdir().unwrap();
            let runtime_dir = temp.path().join("forge/_runtime");
            fs::create_dir_all(&runtime_dir).unwrap();

            let missing = load_cached_status(&runtime_dir);
            assert!(missing.quota_cache.is_none());
            assert!(missing.persona_matrix.assignments.is_empty());
            assert!(is_status_cache_stale(missing.quota_cache.as_ref(), 1000));

            let cache = QuotaCache::new(
                1000,
                vec![ModelQuotaInfo {
                    category: "Claude Models".to_string(),
                    limit_type: "5-hour limit".to_string(),
                    percentage_remaining: Some(75),
                    is_exhausted: false,
                    reset_time: Some("2000".to_string()),
                }],
            );
            cache.write_to_file(&runtime_dir).unwrap();

            let mut matrix = PersonaMatrix::default();
            matrix.assignments.insert(
                "smith".to_string(),
                PersonaModelConfig {
                    model: "claude-sonnet-4-6".to_string(),
                    effort: "medium".to_string(),
                },
            );
            matrix.write_to_file(&runtime_dir).unwrap();

            let loaded = load_cached_status(&runtime_dir);
            assert!(loaded.quota_cache.is_some());
            assert_eq!(
                loaded.persona_matrix.get("smith").unwrap().model,
                "claude-sonnet-4-6"
            );
            assert!(!is_status_cache_stale(loaded.quota_cache.as_ref(), 1100));
            assert!(is_status_cache_stale(
                loaded.quota_cache.as_ref(),
                1000 + DEFAULT_QUOTA_CACHE_TTL_SECS
            ));
        }
    }
}
