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
    let data = dashboard::get_dashboard_data(&cwd, &manifest)?;

    println!(
        "\n{} {} (v{})",
        style("Forge Facility Status:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    );

    println!(
        "Overall Phase: {}",
        style(manifest.compute_status()).magenta()
    );

    println!(
        "Product Vision: {}\n",
        ui::format_status(&manifest.vision.status.to_string())
    );

    if let Some(focus) = data.production_focus {
        println!("{}", style("Production Focus:").bold().yellow());
        detail::display_spec_detail(&cwd, &focus)?;
        println!();
    }

    if !data.backlog.is_empty() {
        println!("{}", style("Facility Backlog:").bold().yellow().dim());
        for spec in data.backlog {
            let status = spec.compute_status();
            println!(
                "  {} [{}] {}: {}",
                style("→").yellow().dim(),
                spec.id,
                style(&spec.title).bold().dim(),
                ui::format_status(&status.to_string())
            );
        }
        println!();
    }

    if !data.strategic.is_empty() {
        println!("{}", style("Strategic Backlog:").bold().dim());
        for spec in data.strategic {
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

    if !data.completed.is_empty() {
        println!("{}", style("Facility Archive:").bold().dim());
        for spec in data.completed {
            let status = spec.compute_status();
            println!(
                "  {} [{}] {}: {}",
                style("✓").green().dim(),
                spec.id,
                style(&spec.title).dim(),
                ui::format_status(&status.to_string())
            );
        }
        println!();
    }

    Ok(())
}
