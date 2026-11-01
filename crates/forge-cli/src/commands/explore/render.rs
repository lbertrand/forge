use super::model::{SpecSummary, is_active_specification_status};
use console::style;
use forge_core::pure::task_machine::SpecificationStatus;
use forge_core::registry::Manifest;
use std::fmt::Write;

pub fn render_level1_header(manifest: &Manifest, show_all: bool) -> String {
    let mut active_count = 0;
    let mut verified_count = 0;

    for s in &manifest.specifications {
        let status = if s.computed_status != SpecificationStatus::default() {
            s.computed_status
        } else {
            s.compute_status()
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

pub fn format_level1_spec_label(summary: &SpecSummary) -> String {
    let line1 = format!("[{}] {} — {}", summary.id, summary.title, summary.status);

    let total = summary.total();
    let completed = summary.completed();
    let (bar, percentage) = if total == 0 {
        ("[□□□□□□□□□□]".to_string(), 0)
    } else {
        let done = completed.min(total);
        let pct = (done as f64 / total as f64 * 100.0) as usize;
        let width = 10;
        let filled = (done * width) / total;
        let empty = width - filled;
        (
            format!("[{}{}]", "■".repeat(filled), "□".repeat(empty)),
            pct,
        )
    };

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
