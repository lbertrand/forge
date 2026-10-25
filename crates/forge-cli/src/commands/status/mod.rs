use anyhow::Result;
use console::style;
use forge_core::pure::model_resolution::ModelQuotaProvider;
use forge_core::registry;
use forge_core::sync::SyncTool;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;

pub mod dashboard;
pub mod detail;
pub mod ui;

pub use ui::{render_background_spinner, render_quota_table};

#[cfg(test)]
mod tests;

pub fn run(cwd: PathBuf) -> Result<()> {
    let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
    let is_interactive = std::io::stdout().is_terminal();
    run_status(cwd, &mut std::io::stdout(), &quota_provider, is_interactive)
}

pub fn run_with_writer<W: std::io::Write + 'static>(cwd: PathBuf, writer: &mut W) -> Result<()> {
    let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
    run_with_writer_and_provider(cwd, writer, &quota_provider)
}

pub fn run_with_writer_and_provider<W: std::io::Write + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    quota_provider: &dyn ModelQuotaProvider,
) -> Result<()> {
    let is_stdout =
        std::any::TypeId::of::<W>() == std::any::TypeId::of::<std::io::Stdout>();
    let is_interactive = is_stdout && std::io::stdout().is_terminal();
    run_status(cwd, writer, quota_provider, is_interactive)
}

pub fn run_status<W: std::io::Write>(
    cwd: PathBuf,
    writer: &mut W,
    quota_provider: &dyn ModelQuotaProvider,
    is_interactive: bool,
) -> Result<()> {
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        anyhow::bail!("Manifest not found in forge/registry/. Run 'forge init' first.");
    }

    let manifest = registry::read_manifest(&manifest_path, None)?;
    let data = dashboard::get_dashboard_data(&root, &manifest)?;

    let runtime_dir = root.join("forge/_runtime");
    let cached = dashboard::load_cached_status(&runtime_dir);
    let quotas = cached
        .quota_cache
        .as_ref()
        .map_or(&[][..], |c| c.quotas.as_slice());
    let matrix = &cached.persona_matrix;

    let mut buf: Vec<u8> = Vec::new();

    writeln!(
        &mut buf,
        "\n{} {} (v{})",
        style("Forge Facility Status:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    )?;

    write!(&mut buf, "{}", render_quota_table(quotas))?;

    if !matrix.assignments.is_empty() {
        writeln!(&mut buf, "{}", style("Persona Model Matrix:").bold().cyan())?;
        let mut sorted_personas: Vec<_> = matrix.assignments.iter().collect();
        sorted_personas.sort_by(|(a, _), (b, _)| a.cmp(b));
        for (persona, cfg) in sorted_personas {
            let pairing_label =
                if (persona == "inspector" || persona == "auditor" || persona == "chief")
                    && matrix.adversarial_pairing_active
                {
                    format!(" {}", style("[Adversarial: Active]").green().dim())
                } else {
                    String::new()
                };
            writeln!(
                &mut buf,
                "  • {:<11} -> {:<25} (effort: {:<6}){}",
                style(persona).white().bold(),
                style(&cfg.model).yellow(),
                style(&cfg.effort).cyan(),
                pairing_label
            )?;
        }
        writeln!(&mut buf)?;
    } else {
        writeln!(
            &mut buf,
            "{} {}\n",
            style("Persona Model Matrix:").bold().cyan(),
            style("CLI System Default (Unpinned)").dim()
        )?;
    }

    // 1. Run Registry Sync Audit (Read-Only)
    let sync_tool = SyncTool::new(&root);
    if let Some(report) = sync_tool.sync().ok().filter(|r| !r.is_empty()) {
        writeln!(
            &mut buf,
            "{}",
            style("Registry Consistency Warnings:").bold().yellow()
        )?;
        for inc in report.inconsistencies {
            writeln!(&mut buf, "  {} {}", style("⚠").yellow(), style(inc).yellow())?;
        }
        for warning in report.ears_warnings {
            writeln!(&mut buf, "  {} {}", style("⚠").yellow(), style(warning).dim())?;
        }
        writeln!(&mut buf)?;
    }

    writeln!(
        &mut buf,
        "Overall Phase: {}",
        ui::format_status(&manifest.compute_status().to_string())
    )?;

    writeln!(
        &mut buf,
        "Product Vision: {}\n",
        ui::format_status(&manifest.vision.status.to_string())
    )?;

    if let Some(ref focus) = data.production_focus {
        writeln!(&mut buf, "{}", style("Production Focus:").bold().yellow())?;
        detail::display_spec_detail_with_writer(&root, focus, &mut buf)?;
        writeln!(&mut buf)?;
    }

    if !data.backlog.is_empty() {
        writeln!(
            &mut buf,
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
                String::new()
            };

            writeln!(
                &mut buf,
                "  {} [{}] {} {}",
                style("→").yellow(),
                ui::style_for_status(&status.to_string()).apply_to(&spec.id),
                style(&spec.title).white().bold(),
                style(progress_str).green()
            )?;
        }
        writeln!(&mut buf)?;
    }

    if !data.strategic.is_empty() {
        writeln!(
            &mut buf,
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
                String::new()
            };

            writeln!(
                &mut buf,
                "  {} [{}] {} {}",
                style("→").dim(),
                ui::style_for_status(&status.to_string()).apply_to(&spec.id),
                style(&spec.title).white(),
                style(progress_str).green()
            )?;
        }
        writeln!(&mut buf)?;
    }

    if !data.completed.is_empty() {
        writeln!(
            &mut buf,
            "{} Verified specifications.",
            style(format!("Facility Archive ({}):", data.completed.len()))
                .bold()
                .green()
        )?;
        writeln!(&mut buf)?;
    }

    let rendered = String::from_utf8_lossy(&buf);
    if is_interactive {
        writer.write_all(rendered.as_bytes())?;
    } else {
        let stripped = console::strip_ansi_codes(&rendered);
        writer.write_all(stripped.as_bytes())?;
    }
    writer.flush()?;

    if is_interactive {
        let now_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if dashboard::is_status_cache_stale(cached.quota_cache.as_ref(), now_epoch) {
            let provider =
                crate::commands::work::worker::executor::CLIProvider::discover_from_root(&root);
            let _ = spawn_background_refresh(
                &runtime_dir,
                provider.bin_path(),
                quota_provider,
                writer,
            )?;
        }
    }

    Ok(())
}

pub fn spawn_background_refresh<W: std::io::Write>(
    runtime_dir: &std::path::Path,
    bin_path: &str,
    quota_provider: &dyn ModelQuotaProvider,
    writer: &mut W,
) -> Result<Option<forge_core::pure::model_resolution::QuotaCache>> {
    std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::channel();
        scope.spawn(move || {
            let refreshed = quota_provider.fetch_usage_output(bin_path).and_then(|usage| {
                let quotas = forge_core::pure::model_resolution::parse_usage_output(&usage);
                if quotas.is_empty() {
                    return None;
                }
                let now_epoch = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let cache = forge_core::pure::model_resolution::QuotaCache::new(now_epoch, quotas);
                let _ = cache.write_to_file(runtime_dir);
                let _ = forge_core::pure::model_resolution::resolve_or_reclassify_matrix_with_usage(
                    runtime_dir,
                    bin_path,
                    quota_provider,
                    Some(&usage),
                );
                Some(cache)
            });
            let _ = tx.send(refreshed);
        });

        let mut frame = 0usize;
        write!(writer, "\r{}", render_background_spinner(frame))?;
        writer.flush()?;

        let refreshed_cache = loop {
            match rx.recv_timeout(std::time::Duration::from_millis(15)) {
                Ok(result) => break result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    frame = frame.wrapping_add(1);
                    write!(writer, "\r{}", render_background_spinner(frame))?;
                    writer.flush()?;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break None,
            }
        };

        write!(writer, "\r\x1b[2K")?;
        if let Some(ref cache) = refreshed_cache {
            write!(writer, "{}", render_quota_table(&cache.quotas))?;
        } else {
            writeln!(
                writer,
                "{}",
                style("⚠ Background quota refresh unavailable; retaining cached status.").dim()
            )?;
        }
        writer.flush()?;

        Ok(refreshed_cache)
    })
}
