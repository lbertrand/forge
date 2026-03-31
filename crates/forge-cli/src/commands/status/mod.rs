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
        anyhow::bail!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        );
    };
    let manifest = registry::read_manifest(&manifest_path)?;

    println!(
        "{}",
        style("Forge Production Dashboard")
            .bold()
            .underlined()
            .cyan()
    );
    println!("Project: {}", style(&manifest.project).bold());
    println!(
        "Phase:   {}",
        style(manifest.compute_status(&cwd)?).magenta()
    );
    println!();

    let data = dashboard::get_dashboard_data(&cwd, &manifest)?;

    // 1. Production Focus
    if let Some(spec) = data.production_focus {
        println!("{}", style("PRODUCTION FOCUS").bold().yellow());
        detail::display_spec_detail(&cwd, &spec)?;
        println!();
    }

    // 2. Active Backlog
    if !data.backlog.is_empty() {
        println!("{}", style("ACTIVE BACKLOG").bold().dim());
        for spec in data.backlog {
            let status = spec.compute_status(&cwd)?;
            println!(
                "  - [{}] {}: {}",
                spec.id,
                spec.title,
                ui::format_status(&status.to_string())
            );
        }
        println!();
    }

    // 3. Strategic & Guiding
    if !data.strategic.is_empty() {
        println!("{}", style("STRATEGIC & GUIDING").bold().blue().dim());
        for spec in data.strategic {
            let status = spec.compute_status(&cwd)?;
            println!(
                "  - [{}] {}: {}",
                spec.id,
                spec.title,
                ui::format_status(&status.to_string())
            );
        }
        println!();
    }

    // 4. Verified / Completed
    if !data.completed.is_empty() {
        println!("{}", style("VERIFIED & COMPLETED").bold().green().dim());
        for spec in data.completed {
            println!(
                "  {} [{}] {}",
                style("✓").green().dim(),
                spec.id,
                style(spec.title).dim()
            );
        }
        println!();
    }

    Ok(())
}
