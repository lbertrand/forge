use anyhow::Result;
use console::style;
use forge_core::pure::model_resolution::ModelQuotaProvider;
use forge_core::registry;
use forge_core::sync::SyncTool;
use std::path::PathBuf;

pub mod dashboard;
pub mod detail;
pub mod ui;

#[cfg(test)]
mod tests;

pub fn run(cwd: PathBuf) -> Result<()> {
    let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
    run_with_writer_and_provider(cwd, &mut std::io::stdout(), &quota_provider)
}

pub fn run_with_writer<W: std::io::Write>(cwd: PathBuf, writer: &mut W) -> Result<()> {
    let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
    run_with_writer_and_provider(cwd, writer, &quota_provider)
}

pub fn run_with_writer_and_provider<W: std::io::Write>(
    cwd: PathBuf,
    writer: &mut W,
    quota_provider: &dyn ModelQuotaProvider,
) -> Result<()> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    }

    let manifest = registry::read_manifest(&manifest_path, None)?;
    let data = dashboard::get_dashboard_data(&root, &manifest)?;

    writeln!(
        writer,
        "\n{} {} (v{})",
        style("Forge Facility Status:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    )?;

    let runtime_dir = root.join("forge/_runtime");
    let provider = crate::commands::work::worker::executor::CLIProvider::discover_from_root(&root);
    let usage_str = quota_provider.fetch_usage_output(provider.bin_path());
    let matrix = forge_core::pure::model_resolution::resolve_or_reclassify_matrix_with_usage(
        &runtime_dir,
        provider.bin_path(),
        quota_provider,
        usage_str.as_deref(),
    );

    if let Some(ref usage) = usage_str {
        let quota_list = forge_core::pure::model_resolution::parse_usage_output(usage);
        if !quota_list.is_empty() {
            writeln!(writer, "{}", style("Model Quota Usage:").bold().cyan())?;
            for q in quota_list {
                let status_styled = if q.is_exhausted {
                    style("0% (EXHAUSTED)".to_string()).red().bold()
                } else if let Some(pct) = q.percentage_remaining {
                    style(format!("{}% remaining", pct)).green()
                } else {
                    style("Active".to_string()).dim()
                };

                let reset_str = q
                    .reset_time
                    .as_ref()
                    .map(|t| format!(" (resets: {})", t))
                    .unwrap_or_default();

                writeln!(
                    writer,
                    "  • {:<25} | {:<25} -> {}{}",
                    style(&q.category).white().bold(),
                    style(&q.limit_type).dim(),
                    status_styled,
                    style(reset_str).dim()
                )?;
            }
            writeln!(writer)?;
        }
    }

    if !matrix.assignments.is_empty() {
        writeln!(writer, "{}", style("Persona Model Matrix:").bold().cyan())?;
        for (persona, cfg) in &matrix.assignments {
            let pairing_label =
                if (persona == "inspector" || persona == "auditor" || persona == "chief")
                    && matrix.adversarial_pairing_active
                {
                    format!(" {}", style("[Adversarial: Active]").green().dim())
                } else {
                    "".to_string()
                };
            writeln!(
                writer,
                "  • {:<11} -> {:<25} (effort: {:<6}){}",
                style(persona).white().bold(),
                style(&cfg.model).yellow(),
                style(&cfg.effort).cyan(),
                pairing_label
            )?;
        }
        writeln!(writer)?;
    } else {
        writeln!(
            writer,
            "{} {}\n",
            style("Persona Model Matrix:").bold().cyan(),
            style("CLI System Default (Unpinned)").dim()
        )?;
    }

    // 1. Run Registry Sync Audit (Read-Only)
    let sync_tool = SyncTool::new(&root);
    if let Some(report) = sync_tool.sync().ok().filter(|r| !r.is_empty()) {
        writeln!(
            writer,
            "{}",
            style("Registry Consistency Warnings:").bold().yellow()
        )?;
        for inc in report.inconsistencies {
            writeln!(writer, "  {} {}", style("⚠").yellow(), style(inc).yellow())?;
        }
        for warning in report.ears_warnings {
            writeln!(writer, "  {} {}", style("⚠").yellow(), style(warning).dim())?;
        }
        writeln!(writer)?;
    }

    writeln!(
        writer,
        "Overall Phase: {}",
        ui::format_status(&manifest.compute_status().to_string())
    )?;

    writeln!(
        writer,
        "Product Vision: {}\n",
        ui::format_status(&manifest.vision.status.to_string())
    )?;

    if let Some(ref focus) = data.production_focus {
        writeln!(writer, "{}", style("Production Focus:").bold().yellow())?;
        detail::display_spec_detail_with_writer(&root, focus, writer)?;
        writeln!(writer)?;
    }

    if !data.backlog.is_empty() {
        writeln!(
            writer,
            "{}",
            style(format!("Facility Backlog ({}):", data.backlog.len()))
                .bold()
                .cyan()
        )?;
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

            writeln!(
                writer,
                "  {} [{}] {} {}",
                style("→").yellow(),
                ui::style_for_status(&status.to_string()).apply_to(&spec.id),
                style(&spec.title).white().bold(),
                style(progress_str).green()
            )?;
        }
        writeln!(writer)?;
    }

    if !data.strategic.is_empty() {
        writeln!(
            writer,
            "{}",
            style(format!("Strategic Backlog ({}):", data.strategic.len()))
                .bold()
                .magenta()
        )?;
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

            writeln!(
                writer,
                "  {} [{}] {} {}",
                style("→").dim(),
                ui::style_for_status(&status.to_string()).apply_to(&spec.id),
                style(&spec.title).white(),
                style(progress_str).green()
            )?;
        }
        writeln!(writer)?;
    }

    if !data.completed.is_empty() {
        writeln!(
            writer,
            "{} Verified specifications.",
            style(format!("Facility Archive ({}):", data.completed.len()))
                .bold()
                .green()
        )?;
        writeln!(writer)?;
    }

    Ok(())
}
