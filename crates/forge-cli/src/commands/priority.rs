use anyhow::{Result, anyhow};
use console::style;
use dialoguer::{Sort, theme::ColorfulTheme};
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    let workspace = WorkspaceManager::new(&cwd);

    // 0. Ensure the workspace is clean before starting
    if workspace.is_inside_work_tree() && !workspace.is_sanitary()? {
        anyhow::bail!(
            "{} Workspace is not clean. Please commit or stash changes before managing priority.",
            style("⚠").red()
        );
    }

    let manifest_path = cwd.join("forge/registry/manifest.json");
    if !manifest_path.exists() {
        return Err(anyhow!(
            "Manifest not found at {}. Run 'forge init' first.",
            manifest_path.display()
        ));
    }

    let mut manifest = registry::read_manifest(&manifest_path)?;

    // 1. Filter eligible specifications (APPROVED or IMPLEMENTATION with a blueprint)
    let mut eligible_specs = Vec::new();
    for spec in &manifest.specifications {
        if spec.id == "S0000" || spec.blueprint.is_none() {
            continue;
        }
        let status = spec.compute_status(&cwd)?;
        if status == BlueprintStatus::Approved || status == BlueprintStatus::Implementation {
            eligible_specs.push(spec.clone());
        }
    }

    if eligible_specs.is_empty() {
        println!(
            "{}",
            style("No eligible specifications (APPROVED or IMPLEMENTATION) found to prioritize.")
                .yellow()
        );
        return Ok(());
    }

    // 2. Prepare the list for the UI, respecting current schedule
    let current_schedule = manifest.production_schedule.clone().unwrap_or_default();

    // Sort eligible specs by current schedule position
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

    // 3. Interactive Reordering (Sort)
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

    // 4. Update the manifest based on the new order
    let mut new_schedule = Vec::new();
    println!();
    println!("{}", style("Updated Production Schedule:").bold().yellow());
    for (i, &idx) in sorted_indices.iter().enumerate() {
        let spec_id = &eligible_specs[idx].id;
        new_schedule.push(spec_id.clone());
        println!(
            "  {}. [{}] {}",
            i + 1,
            style(spec_id).bold(),
            style(&eligible_specs[idx].title).dim()
        );
    }

    manifest.production_schedule = Some(new_schedule);
    registry::write_manifest(&manifest_path, &manifest)?;

    println!();
    println!(
        "{}",
        style("✔ Production schedule saved successfully.")
            .green()
            .bold()
    );

    // 5. Automatic commit
    if let Err(e) = workspace.commit_file(
        "forge/registry/manifest.json",
        "chore: update production schedule",
    ) {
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
