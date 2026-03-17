use anyhow::Result;
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry;
use std::path::Path;

pub struct DashboardData {
    pub production_focus: Option<registry::SpecificationEntry>,
    pub backlog: Vec<registry::SpecificationEntry>,
    pub strategic: Vec<registry::SpecificationEntry>,
    pub completed: Vec<registry::SpecificationEntry>,
}

pub fn get_dashboard_data(cwd: &Path, manifest: &registry::Manifest) -> Result<DashboardData> {
    let schedule = manifest.production_schedule.clone().unwrap_or_default();

    let mut active_with_blueprint = Vec::new();
    let mut strategic = Vec::new();
    let mut completed = Vec::new();

    for spec in &manifest.specifications {
        if spec.id == "S0000" {
            continue;
        }

        let status = spec.compute_status(cwd)?;

        if status == BlueprintStatus::Verified || status == BlueprintStatus::Deprecated {
            completed.push(spec.clone());
        } else if spec.blueprint.is_none() {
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
