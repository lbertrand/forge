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
    let persona_matrix = PersonaMatrix::read_from_file(runtime_dir).unwrap_or_default();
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
