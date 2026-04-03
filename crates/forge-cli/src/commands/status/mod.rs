use anyhow::Result;
use console::style;
use forge_core::registry;
use std::path::PathBuf;

pub mod dashboard;
pub mod detail;
pub mod ui;

#[cfg(test)]
mod tests;

pub fn run(cwd: PathBuf) -> Result<()> {
    let manifest_json = cwd.join("forge/registry/manifest.json");
    let manifest_toon = cwd.join("forge/registry/manifest.toon");

    let manifest_path = if manifest_toon.exists() {
        manifest_toon
    } else if manifest_json.exists() {
        manifest_json
    } else {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    };

    let manifest = registry::read_manifest(&manifest_path)?;

    println!(
        "\n{} {} (v{})",
        style("Forge Facility Status:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    );

    println!(
        "Overall Phase: {}\n",
        style(manifest.compute_status()).magenta()
    );

    // List Specifications
    let schedule = manifest.production_schedule.clone().unwrap_or_default();

    if !schedule.is_empty() {
        println!("{}", style("Production Focus:").bold().yellow());
        for spec_id in &schedule {
            if let Some(spec) = manifest.specifications.iter().find(|s| s.id == *spec_id) {
                let status = spec.compute_status();
                println!(
                    "  {} [{}] {}: {}",
                    style("→").yellow(),
                    spec.id,
                    style(&spec.title).bold(),
                    ui::format_status(&status.to_string())
                );
            }
        }
        println!();
    }

    let backlog: Vec<&registry::SpecificationEntry> = manifest
        .specifications
        .iter()
        .filter(|s| !schedule.contains(&s.id) && s.id != "S0000")
        .collect();

    if !backlog.is_empty() {
        println!("{}", style("Facility Backlog:").bold().dim());
        for spec in backlog {
            let status = spec.compute_status();
            println!(
                "  {} [{}] {}: {}",
                style("○").dim(),
                spec.id,
                style(&spec.title).dim(),
                ui::format_status(&status.to_string())
            );
        }
        println!();
    }

    Ok(())
}
