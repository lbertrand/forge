use anyhow::Result;
use console::style;
use forge_core::registry;
use forge_core::sync::SyncTool;
use std::path::PathBuf;

pub mod dashboard;
pub mod detail;
pub mod ui;

#[cfg(test)]
mod tests;

pub fn run(cwd: PathBuf) -> Result<()> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    }

    let manifest = registry::read_manifest(&manifest_path)?;
    let data = dashboard::get_dashboard_data(&cwd, &manifest)?;

    println!(
        "\n{} {} (v{})",
        style("Forge Facility Status:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    );

    // 1. Run Registry Sync Audit (Read-Only)
    let sync_tool = SyncTool::new(&cwd);
    if let Some(report) = sync_tool.sync().ok().filter(|r| !r.is_empty()) {
        println!(
            "{}",
            style("Registry Consistency Warnings:").bold().yellow()
        );
        for inc in report.inconsistencies {
            println!("  {} {}", style("⚠").yellow(), style(inc).yellow());
        }
        for warning in report.ears_warnings {
            println!("  {} {}", style("⚠").yellow(), style(warning).dim());
        }
        println!();
    }

    println!(
        "Overall Phase: {}",
        ui::format_status(&manifest.compute_status().to_string())
    );

    println!(
        "Product Vision: {}\n",
        ui::format_status(&manifest.vision.status.to_string())
    );

    if let Some(ref focus) = data.production_focus {
        println!("{}", style("Production Focus:").bold().yellow());
        detail::display_spec_detail(&cwd, focus)?;
        println!();
    }

    if !data.backlog.is_empty() {
        println!(
            "{}",
            style(format!("Facility Backlog ({}):", data.backlog.len()))
                .bold()
                .cyan()
        );
        for spec in &data.backlog {
            let status = spec.compute_status();

            let mut total_tasks = 0;
            let mut total_completed = 0;
            for bp in &spec.blueprints {
                total_tasks += bp.tasks.len();
                total_completed += bp
                    .tasks
                    .iter()
                    .filter(|t| {
                        t.computed_status == registry::TaskStatus::Completed
                            || t.computed_status == registry::TaskStatus::Deprecated
                    })
                    .count();
            }

            let progress_str = if total_tasks > 0 && total_completed > 0 {
                format!(" {}", ui::render_progress_bar(total_completed, total_tasks))
            } else {
                "".to_string()
            };

            println!(
                "  {} [{}] {} {}",
                style("→").yellow(),
                ui::style_for_status(&status.to_string()).apply_to(&spec.id),
                style(&spec.title).white().bold(),
                style(progress_str).green()
            );
        }
        println!();
    }

    if !data.strategic.is_empty() {
        println!(
            "{}",
            style(format!("Strategic Backlog ({}):", data.strategic.len()))
                .bold()
                .magenta()
        );
        for spec in &data.strategic {
            let status = spec.compute_status();

            let mut total_tasks = 0;
            let mut total_completed = 0;
            for bp in &spec.blueprints {
                total_tasks += bp.tasks.len();
                total_completed += bp
                    .tasks
                    .iter()
                    .filter(|t| {
                        t.computed_status == registry::TaskStatus::Completed
                            || t.computed_status == registry::TaskStatus::Deprecated
                    })
                    .count();
            }

            let progress_str = if total_tasks > 0 && total_completed > 0 {
                format!(" {}", ui::render_progress_bar(total_completed, total_tasks))
            } else {
                "".to_string()
            };

            println!(
                "  {} [{}] {} {}",
                style("→").dim(),
                ui::style_for_status(&status.to_string()).apply_to(&spec.id),
                style(&spec.title).white(),
                style(progress_str).green()
            );
        }
        println!();
    }

    if !data.completed.is_empty() {
        println!(
            "{} Verified specifications.",
            style(format!("Facility Archive ({}):", data.completed.len()))
                .bold()
                .green()
        );
        println!();
    }

    Ok(())
}
