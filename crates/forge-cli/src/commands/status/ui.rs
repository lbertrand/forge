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
        return "".to_string();
    }
    let percentage = (completed as f64 / total as f64 * 100.0) as usize;
    let width = 10;
    let filled = (completed * width) / total;
    let empty = width - filled;

    format!(
        "[{}{}] {}%",
        "■".repeat(filled),
        "□".repeat(empty),
        percentage
    )
}
