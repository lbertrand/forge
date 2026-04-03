use console::style;

pub fn format_status(status: &str) -> String {
    match status {
        "COMPLETED" | "APPROVED" => style(status).green().to_string(),
        "VERIFIED" => style(status).cyan().to_string(),
        "IN_PROGRESS" | "IMPLEMENTATION" => style(status).yellow().to_string(),
        "REVIEW" | "PROPOSED" => style(status).magenta().bold().to_string(),
        "READY" => style(status).cyan().to_string(),
        "DEPRECATED" => style(status).dim().to_string(),
        "STUCK" | "DEAD-LETTER" | "MISSING" => style(status).red().bold().to_string(),
        _ => status.to_string(),
    }
}
