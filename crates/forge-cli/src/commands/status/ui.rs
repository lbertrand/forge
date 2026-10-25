use console::{Style, style};
use forge_core::pure::model_resolution::ModelQuotaInfo;

pub fn style_for_status(status: &str) -> Style {
    match status {
        // SUCCESS: Final terminal states (Green)
        "COMPLETED" | "APPROVED" => Style::new().green(),

        // PAST-ACTIVE: Verified but not yet archived (Blue)
        "VERIFIED" | "STABILIZATION" => Style::new().blue(),

        // ACTIVE: In implementation phase (Yellow)
        "IN_PROGRESS" | "IMPLEMENTATION" => Style::new().yellow(),

        // GATE: Waiting for human or review (Magenta)
        "REVIEW" | "PROPOSED" | "DRAFT" | "PLANNING" | "VISION" => Style::new().magenta().bold(),

        // READY: Next in line (Cyan)
        "READY" | "BOOTSTRAPPING" => Style::new().cyan(),

        // PASSIVE: Known but not yet active or no longer relevant (White/Gray)
        "PENDING" | "DEPRECATED" | "IDLE" => Style::new().white(),

        // CRITICAL: Blocked or Failed (Red)
        "STUCK" | "DEAD-LETTER" | "MISSING" => Style::new().red().bold(),

        _ => Style::new(),
    }
}

pub fn format_status(status: &str) -> String {
    style_for_status(status).apply_to(status).to_string()
}

pub fn render_progress_bar(completed: usize, total: usize) -> String {
    if total == 0 {
        return String::new();
    }
    // Clamped because `width - filled` would underflow if a caller ever passed
    // more completed than total. Every caller counts both from the same
    // collection today, so this only guards the invariant.
    let done = completed.min(total);
    let percentage = (done as f64 / total as f64 * 100.0) as usize;
    let width = 10;
    let filled = (done * width) / total;
    let empty = width - filled;

    format!(
        "[{}{}] {}%",
        "■".repeat(filled),
        "□".repeat(empty),
        percentage
    )
}

pub fn render_quota_table(quotas: &[ModelQuotaInfo]) -> String {
    if quotas.is_empty() {
        return format!(
            "{}\n  {}\n\n",
            style("Model Quota Usage:").bold().cyan(),
            style("No cached quota telemetry available").dim()
        );
    }

    let mut out = format!("{}\n", style("Model Quota Usage:").bold().cyan());
    for q in quotas {
        let status_styled = if q.is_exhausted {
            style("0% (EXHAUSTED)".to_string()).red().bold()
        } else if let Some(pct) = q.percentage_remaining {
            style(format!("{pct}% remaining")).green()
        } else {
            style("Active".to_string()).dim()
        };

        let reset_str = q
            .reset_time
            .as_ref()
            .map(|t| format!(" (resets: {t})"))
            .unwrap_or_default();

        out.push_str(&format!(
            "  • {:<25} | {:<25} -> {}{}\n",
            style(&q.category).white().bold(),
            style(&q.limit_type).dim(),
            status_styled,
            style(reset_str).dim()
        ));
    }
    out.push('\n');
    out
}

pub fn render_background_spinner(frame: usize) -> String {
    const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let glyph = FRAMES[frame % FRAMES.len()];
    format!(
        "{} {}",
        style(glyph).cyan().bold(),
        style("Refreshing model quota telemetry in background...").dim()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_rendering_a_progress_bar {
        use super::*;

        #[test]
        fn should_render_nothing_without_any_tasks() {
            assert_eq!(render_progress_bar(0, 0), "");
        }

        #[test]
        fn should_scale_the_bar_to_the_completed_share() {
            assert_eq!(render_progress_bar(0, 10), "[□□□□□□□□□□] 0%");
            assert_eq!(render_progress_bar(5, 10), "[■■■■■□□□□□] 50%");
            assert_eq!(render_progress_bar(10, 10), "[■■■■■■■■■■] 100%");
        }

        /// `width - filled` would underflow here, panicking in debug builds.
        #[test]
        fn should_clamp_when_completed_exceeds_total() {
            assert_eq!(render_progress_bar(15, 10), "[■■■■■■■■■■] 100%");
        }
    }

    mod when_rendering_quota_table_and_spinner {
        use super::*;
        use forge_core::pure::model_resolution::ModelQuotaInfo;

        #[test]
        fn should_render_empty_state_when_no_quotas_are_cached() {
            let rendered = render_quota_table(&[]);
            let plain = console::strip_ansi_codes(&rendered);
            assert!(plain.contains("Model Quota Usage:"));
            assert!(plain.contains("No cached quota telemetry available"));
        }

        #[test]
        fn should_render_populated_quota_rows_for_exhausted_percentage_and_active_tiers() {
            let quotas = vec![
                ModelQuotaInfo {
                    category: "Claude Models".to_string(),
                    limit_type: "5-hour limit".to_string(),
                    percentage_remaining: Some(0),
                    is_exhausted: true,
                    reset_time: Some("2026-07-17T16:10:26Z".to_string()),
                },
                ModelQuotaInfo {
                    category: "Gemini Pro Models".to_string(),
                    limit_type: "5-hour limit".to_string(),
                    percentage_remaining: Some(85),
                    is_exhausted: false,
                    reset_time: Some("2026-07-17T18:00:00Z".to_string()),
                },
                ModelQuotaInfo {
                    category: "Flash Lite".to_string(),
                    limit_type: "Unlimited".to_string(),
                    percentage_remaining: None,
                    is_exhausted: false,
                    reset_time: None,
                },
            ];
            let rendered = render_quota_table(&quotas);
            let plain = console::strip_ansi_codes(&rendered);
            assert!(plain.contains("Model Quota Usage:"));
            assert!(plain.contains("Claude Models"));
            assert!(plain.contains("0% (EXHAUSTED)"));
            assert!(plain.contains("(resets: 2026-07-17T16:10:26Z)"));
            assert!(plain.contains("Gemini Pro Models"));
            assert!(plain.contains("85% remaining"));
            assert!(plain.contains("Flash Lite"));
            assert!(plain.contains("Active"));
        }

        #[test]
        fn should_render_background_spinner_frames_deterministically() {
            let frame0 = render_background_spinner(0);
            let frame1 = render_background_spinner(1);
            let plain0 = console::strip_ansi_codes(&frame0);
            let plain1 = console::strip_ansi_codes(&frame1);
            assert!(plain0.contains("Refreshing model quota telemetry in background..."));
            assert!(plain1.contains("Refreshing model quota telemetry in background..."));
            assert_ne!(plain0, plain1);
        }
    }

    mod when_formatting_statuses {
        use super::*;

        #[test]
        fn should_format_all_known_status_variants() {
            let variants = vec![
                "COMPLETED",
                "VERIFIED",
                "IN_PROGRESS",
                "IMPLEMENTATION",
                "REVIEW",
                "PROPOSED",
                "READY",
                "VERIFIED",
                "DEPRECATED",
                "STUCK",
                "DEAD-LETTER",
                "MISSING",
            ];
            for v in variants {
                let formatted = format_status(v);
                assert!(formatted.contains(v));
            }
            assert_eq!(format_status("UNKNOWN"), "UNKNOWN");
        }
    }
}
