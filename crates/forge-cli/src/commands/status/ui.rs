use console::Style;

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
}
