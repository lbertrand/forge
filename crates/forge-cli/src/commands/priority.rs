use anyhow::{Result, anyhow};
use console::style;
use dialoguer::{Sort, theme::ColorfulTheme};
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use std::path::{Path, PathBuf};

pub async fn run(cwd: PathBuf) -> Result<()> {
    let workspace = WorkspaceManager::new(&cwd);

    // 0. Ensure the workspace is clean before starting
    if let Err(e) = check_workspace_sanitary(&workspace) {
        anyhow::bail!("{} {}", style("⚠").red(), e);
    }

    let manifest_json = cwd.join("forge/registry/manifest.json");
    let manifest_toon = cwd.join("forge/registry/manifest.toon");

    let manifest_path = if manifest_toon.exists() {
        manifest_toon
    } else if manifest_json.exists() {
        manifest_json
    } else {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    };

    let mut manifest = registry::read_manifest(&manifest_path)?;

    // 1. Get eligible specifications
    let eligible_specs = get_eligible_specs(&manifest);

    if eligible_specs.is_empty() {
        println!("{}", style("No eligible specifications (APPROVED or IMPLEMENTATION with a blueprint) found to prioritize.").yellow());
        return Ok(());
    }

    let items: Vec<String> = eligible_specs
        .iter()
        .map(|s| format!("[{}] {}", s.id, s.title))
        .collect();

    println!("{}", style("Forge Production Scheduler").bold().cyan());
    println!(
        "{}",
        style("Reorder specifications to define the production schedule.").dim()
    );
    println!(
        "{}",
        style("Use Up/Down to navigate, Space to pick up/drop, and Enter to confirm.").dim()
    );
    println!();

    // 2. Interactive Reordering (Sort)
    let sorted_indices = Sort::with_theme(&ColorfulTheme::default())
        .with_prompt("Order specifications (top is highest priority)")
        .items(&items)
        .report(false)
        .interact_opt()?;

    let sorted_indices = match sorted_indices {
        Some(indices) => indices,
        None => {
            println!(
                "{}",
                style("Prioritization cancelled. No changes made.").yellow()
            );
            return Ok(());
        }
    };

    // 3. Apply the new order
    apply_prioritization(
        &manifest_path,
        &mut manifest,
        &eligible_specs,
        &sorted_indices,
        &workspace,
    )?;

    Ok(())
}

pub fn apply_prioritization(
    manifest_path: &Path,
    manifest: &mut registry::Manifest,
    eligible_specs: &[registry::SpecificationEntry],
    sorted_indices: &[usize],
    workspace: &WorkspaceManager,
) -> Result<()> {
    // 3. Update the manifest based on the new order
    let new_schedule = update_schedule_from_indices(eligible_specs, sorted_indices);
    println!();
    println!("{}", style("Updated Production Schedule:").bold().yellow());
    for (i, spec_id) in new_schedule.iter().enumerate() {
        let empty = "".to_string();
        let spec_title = eligible_specs
            .iter()
            .find(|s| &s.id == spec_id)
            .map(|s| &s.title)
            .unwrap_or(&empty);
        println!(
            "  {}. [{}] {}",
            i + 1,
            style(spec_id).bold(),
            style(spec_title).dim()
        );
    }

    manifest.production_schedule = Some(new_schedule);
    registry::write_manifest(manifest_path, manifest)?;

    println!();
    println!(
        "{}",
        style("✔ Production schedule saved successfully.")
            .green()
            .bold()
    );

    // 4. Automatic commit
    if let Err(e) = workspace.commit_file(manifest_path, "chore: update production schedule") {
        println!(
            "  {} Failed to auto-commit manifest changes: {}",
            style("⚠").red(),
            e
        );
    } else {
        println!(
            "  {} Priority changes committed to history.",
            style("✓").green().dim()
        );
    }

    Ok(())
}

fn check_workspace_sanitary(workspace: &WorkspaceManager) -> Result<()> {
    if workspace.is_inside_work_tree() && !workspace.is_sanitary()? {
        return Err(anyhow!(
            "Workspace is not clean. Please commit or stash changes before managing priority."
        ));
    }
    Ok(())
}

pub fn update_schedule_from_indices(
    eligible_specs: &[registry::SpecificationEntry],
    indices: &[usize],
) -> Vec<String> {
    let mut new_schedule = Vec::new();
    for &idx in indices {
        if idx < eligible_specs.len() {
            new_schedule.push(eligible_specs[idx].id.clone());
        }
    }
    new_schedule
}

fn get_eligible_specs(
    manifest: &registry::Manifest,
) -> Vec<registry::SpecificationEntry> {
    let mut eligible_specs = Vec::new();
    for spec in &manifest.specifications {
        if spec.id == "S0000" || spec.blueprints.is_empty() {
            continue;
        }
        let status = spec.compute_status();
        if status == BlueprintStatus::Approved || status == BlueprintStatus::Implementation {
            eligible_specs.push(spec.clone());
        }
    }

    // Sort focus by current schedule position
    let current_schedule = manifest.production_schedule.clone().unwrap_or_default();
    eligible_specs.sort_by(|a, b| {
        let pos_a = current_schedule
            .iter()
            .position(|s| s == &a.id)
            .unwrap_or(usize::MAX);
        let pos_b = current_schedule
            .iter()
            .position(|s| s == &b.id)
            .unwrap_or(usize::MAX);
        pos_a.cmp(&pos_b)
    });

    eligible_specs
}
