pub mod detectors;
pub mod findings;
pub mod noise;
#[cfg(test)]
mod tests;

use crate::commands::work::utils::timestamp;
use std::io::Write;

/// Operational context for log processing, passed through the filter pipeline.
pub struct LogContext<'a> {
    pub agent_tag: &'a str,
    pub global_id: &'a str,
    pub suppressing_error: &'a mut bool,
    pub critical_error: &'a mut Option<String>,
    pub last_line: &'a mut Option<String>,
    pub is_critical: bool,
}

/// Orchestrates the decomposition of log processing into a pipeline of specialized filters.
/// This addresses the modularity threshold (RE-28).
pub fn process_log_line(
    line: &str,
    log_file: &mut Option<std::fs::File>,
    agent_tag: &str,
    global_id: &str,
    suppressing_error: &mut bool,
    critical_error: &mut Option<String>,
    last_line: &mut Option<String>,
) {
    // Audit: Persistence Gate (always happens first)
    if let Some(f) = log_file.as_mut() {
        write_to_log_file(f, line);
    }

    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let cleaned_line = clean_line(trimmed);
    let mut context = LogContext {
        agent_tag,
        global_id,
        suppressing_error,
        critical_error,
        last_line,
        is_critical: false,
    };

    // Filter Pipeline: Each filter returns true if processing should stop (line suppressed).
    detectors::critical_error_detector(&mut context, cleaned_line);
    detectors::success_detector(&mut context, cleaned_line);

    if detectors::quota_filter(&mut context, cleaned_line)
        || detectors::error_dump_filter(&mut context, cleaned_line, line)
        || noise::noise_filter(&mut context, cleaned_line)
        || noise::infrastructure_noise_filter(&mut context, cleaned_line)
        || detectors::mcp_error_filter(&mut context, cleaned_line)
        || noise::verbose_runtime_noise_filter(&mut context, cleaned_line)
        || findings::json_finding_filter(&mut context, cleaned_line)
        || noise::pulse_noise_filter(&mut context, cleaned_line)
        || noise::deduplication_filter(&mut context, cleaned_line)
    {
        return;
    }

    // Emit if not suppressed by any filter
    emit_log_line(&mut context, cleaned_line);
}

fn write_to_log_file(f: &mut std::fs::File, line: &str) {
    let char_count = line.chars().count();
    if char_count > 20_000 {
        let prefix: String = line.chars().take(1000).collect();
        let suffix: String = line.chars().skip(char_count - 1000).collect();
        let truncated = format!(
            "{} ... [TRUNCATED {} characters] ... {}",
            prefix,
            char_count - 2000,
            suffix
        );
        let _ = writeln!(f, "{truncated}");
    } else {
        let _ = writeln!(f, "{line}");
    }
    let _ = f.flush();
}

fn clean_line(trimmed: &str) -> &str {
    let s = trimmed
        .strip_prefix("ERROR: logging before google.Init: ")
        .unwrap_or(trimmed)
        .trim();
    // Strip glog-style prefix if present (e.g., E0605 21:10:18.368523 25743 log.go:398])
    if (s.starts_with('I') || s.starts_with('W') || s.starts_with('E') || s.starts_with('F'))
        && s.len() > 5
        && s.as_bytes()[1..5].iter().all(u8::is_ascii_digit)
        && s.as_bytes()[5] == b' '
        && let Some(idx) = s.find(']')
    {
        return s[idx + 1..].trim();
    }
    trimmed
}

fn emit_log_line(context: &mut LogContext, cleaned_line: &str) {
    let formatted = crate::commands::work::worker::stream_processor::format_terminal_markdown(
        cleaned_line,
        context.global_id,
    );
    println!(
        "[{}] [{}] [{}] {}",
        timestamp(),
        context.agent_tag,
        context.global_id,
        formatted
    );
    *context.last_line = Some(formatted);
}
