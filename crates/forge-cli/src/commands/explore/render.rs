use super::model::{
    ArtifactTarget, Level2Choice, SpecSummary, TaskCounts, compute_task_counts,
    is_active_specification_status, resolve_task_status,
};
use console::style;
use forge_core::pure::task_machine::{BlueprintStatus, PulsePhase, SpecificationStatus};
use forge_core::registry::{Manifest, SpecificationEntry};
use std::fmt::Write;

pub fn render_level1_header(manifest: &Manifest, show_all: bool) -> String {
    let mut active_count = 0;
    let mut verified_count = 0;

    for spec in &manifest.specifications {
        let status = if spec.computed_status != SpecificationStatus::default() {
            spec.computed_status
        } else {
            spec.compute_status()
        };
        if is_active_specification_status(status) {
            active_count += 1;
        } else {
            verified_count += 1;
        }
    }

    let mut out = String::new();
    let _ = writeln!(
        &mut out,
        "{} {} (v{})",
        style("Forge Specification Explorer:").bold().cyan(),
        style(&manifest.project).bold(),
        manifest.version
    );

    if show_all {
        let _ = writeln!(
            &mut out,
            "Showing: All Specifications ({active_count} active, {verified_count} verified)\n"
        );
    } else {
        let _ = writeln!(
            &mut out,
            "Showing: Active Specifications ({active_count} active, {verified_count} verified hidden)\n"
        );
    }

    out
}

pub fn render_progress_bar_10(completed: usize, total: usize) -> (String, usize) {
    if total == 0 {
        ("[□□□□□□□□□□]".to_string(), 0)
    } else {
        let done = completed.min(total);
        let percentage = (done as f64 / total as f64 * 100.0) as usize;
        let width = 10;
        let filled = (done * width) / total;
        let empty = width - filled;
        (
            format!("[{}{}]", "■".repeat(filled), "□".repeat(empty)),
            percentage,
        )
    }
}

pub fn format_task_counts_summary(counts: &TaskCounts) -> String {
    let mut parts = Vec::new();
    parts.push(format!("{}/{} completed", counts.completed, counts.total));
    if counts.ready > 0 {
        parts.push(format!("{} ready", counts.ready));
    }
    if counts.in_progress > 0 {
        parts.push(format!("{} in progress", counts.in_progress));
    }
    if counts.pending > 0 {
        parts.push(format!("{} pending", counts.pending));
    }
    if counts.other_active > 0 {
        parts.push(format!("{} other", counts.other_active));
    }
    parts.join(", ")
}

pub fn format_level1_spec_label(summary: &SpecSummary) -> String {
    let line1 = format!("[{}] {} — {}", summary.id, summary.title, summary.status);

    let total = summary.total();
    let completed = summary.completed();
    let (bar, percentage) = render_progress_bar_10(completed, total);

    let mut breakdown = Vec::new();
    breakdown.push(format!("{completed}/{total} done"));
    if summary.ready() > 0 {
        breakdown.push(format!("{} ready", summary.ready()));
    }
    if summary.in_progress() > 0 {
        breakdown.push(format!("{} in progress", summary.in_progress()));
    }
    if summary.pending() > 0 {
        breakdown.push(format!("{} pending", summary.pending()));
    }
    if summary.other_active() > 0 {
        breakdown.push(format!("{} other", summary.other_active()));
    }
    if summary.blueprint_count == 1 {
        breakdown.push("1 blueprint".to_string());
    } else {
        breakdown.push(format!("{} blueprints", summary.blueprint_count));
    }

    let line2 = format!("          {bar} {percentage}% ({})", breakdown.join(" • "));
    format!("{line1}\n{line2}")
}

pub fn format_level1_toggle_label(verified_count: usize, show_all: bool) -> String {
    if show_all {
        "Hide Verified / Archived Specifications".to_string()
    } else if verified_count > 0 {
        format!("Show Verified / Archived Specifications ({verified_count})")
    } else {
        "Show Verified / Archived Specifications".to_string()
    }
}

pub fn format_level2_choice_label(choice: &Level2Choice) -> String {
    match choice {
        Level2Choice::Inspect(ArtifactTarget::Task {
            blueprint_id,
            task_id,
            title,
            status,
            ..
        }) => {
            format!("📖 Task [{blueprint_id}-{task_id}] {title} ({status})")
        }
        Level2Choice::Inspect(ArtifactTarget::Blueprint {
            blueprint_id,
            title,
            ..
        }) => {
            format!("📐 Blueprint [{blueprint_id}] {title}")
        }
        Level2Choice::Inspect(ArtifactTarget::Specification {
            specification_id, ..
        }) => {
            format!("📜 Specification [{specification_id}] Document (specification.md)")
        }
        Level2Choice::Back => "<- Back to Specifications".to_string(),
        Level2Choice::Exit => "Exit".to_string(),
    }
}

pub fn render_specification_tree(entry: &SpecificationEntry) -> String {
    let mut out = String::new();
    let spec_status = if entry.computed_status != SpecificationStatus::default() {
        entry.computed_status
    } else {
        entry.compute_status()
    };

    let spec_summary = SpecSummary::from_entry(entry);
    let (spec_bar, spec_pct) =
        render_progress_bar_10(spec_summary.completed(), spec_summary.total());
    let spec_counts = format_task_counts_summary(&spec_summary.task_counts);

    let _ = writeln!(out, "Specification Detail: [{}] {}", entry.id, entry.title);
    let _ = writeln!(
        out,
        "Status: {spec_status} {spec_bar} {spec_pct}% ({spec_counts})"
    );

    let bp_count = entry.blueprints.len();
    for (bp_idx, bp) in entry.blueprints.iter().enumerate() {
        let is_last_bp = bp_idx == bp_count - 1;
        let bp_connector = if is_last_bp { "└─" } else { "├─" };
        let bp_status = if bp.computed_status != BlueprintStatus::default() {
            bp.computed_status
        } else {
            bp.compute_status()
        };

        let bp_counts = compute_task_counts(&bp.tasks);
        let (bp_bar, bp_pct) = render_progress_bar_10(bp_counts.completed, bp_counts.total);
        let bp_summary_str = format_task_counts_summary(&bp_counts);

        let _ = writeln!(
            out,
            "  {} [{}] {} — {bp_status}",
            bp_connector, bp.id, bp.title
        );

        let bp_cont = if is_last_bp { "     " } else { "  │  " };
        let _ = writeln!(out, "{bp_cont}{bp_bar} {bp_pct}% ({bp_summary_str})");

        let task_count = bp.tasks.len();
        for (task_idx, task) in bp.tasks.iter().enumerate() {
            let is_last_task = task_idx == task_count - 1;
            let task_connector = if is_last_task { "└─" } else { "├─" };
            let task_prefix = if is_last_bp {
                format!("       {task_connector} ")
            } else {
                format!("  │    {task_connector} ")
            };

            let task_status = resolve_task_status(task);
            let phase_suffix = if task.computed_phase != PulsePhase::Idle {
                format!(" ({})", task.computed_phase)
            } else {
                String::new()
            };

            let _ = writeln!(
                out,
                "{task_prefix}[{}] {}: {task_status}{phase_suffix}",
                task.id, task.title
            );

            let mut dep_items = Vec::new();
            if !task.depends_on.is_empty() {
                dep_items.push(format!("depends_on: {}", task.depends_on.join(", ")));
            }
            if !task.blocks.is_empty() {
                dep_items.push(format!("blocks: {}", task.blocks.join(", ")));
            }
            if !dep_items.is_empty() {
                let dep_prefix = if is_last_bp {
                    if is_last_task {
                        "                "
                    } else {
                        "       │        "
                    }
                } else if is_last_task {
                    "  │             "
                } else {
                    "  │    │        "
                };
                let _ = writeln!(out, "{dep_prefix}({})", dep_items.join(" • "));
            }
        }
    }

    out
}

pub fn render_artifact_view(target: &ArtifactTarget, content: Option<&str>) -> String {
    let label = match target {
        ArtifactTarget::Task {
            specification_id,
            blueprint_id,
            task_id,
            title,
            status,
        } => {
            format!("Task [{specification_id}-{blueprint_id}-{task_id}] {title} ({status})")
        }
        ArtifactTarget::Blueprint {
            specification_id,
            blueprint_id,
            title,
        } => {
            format!("Blueprint [{specification_id}-{blueprint_id}] {title}")
        }
        ArtifactTarget::Specification { specification_id } => {
            format!("Specification [{specification_id}]")
        }
    };

    let width = label.len().clamp(60, 80);
    let border = "═".repeat(width);

    let mut out = String::new();
    let _ = writeln!(out, "{border}");
    let _ = writeln!(out, "{}", style(&label).bold().cyan());
    let _ = writeln!(out, "{border}\n");

    if let Some(body) = content {
        let _ = writeln!(out, "{body}");
    } else {
        let expected_path = target.relative_path();
        let _ = writeln!(
            out,
            "{}",
            style(format!(
                "⚠ Warning: Missing definition file on disk for {label}."
            ))
            .yellow()
        );
        let _ = writeln!(out, "Expected at: {expected_path}\n");
    }

    out
}
