use super::LogContext;
use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::stream_processor::format_terminal_markdown;

/// Elevates JSON-formatted findings and verdicts to the console (RE-10).
pub fn json_finding_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    if cleaned_line.starts_with('{')
        && cleaned_line.ends_with('}')
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(cleaned_line)
        && let Some(t) = v.get("type").and_then(|t| t.as_str())
    {
        if t == "VERDICT" || t == "CHECKPOINT" {
            let agent = v.get("agent").and_then(|a| a.as_str()).unwrap_or("AGENT");
            let verdict = v.get("verdict").and_then(|v| v.as_str()).unwrap_or("");
            let details = v.get("details").and_then(|d| d.as_str()).unwrap_or("");

            println!(
                "\n[{}] [{}] [{}] {} {}",
                timestamp(),
                agent,
                context.global_id,
                t,
                verdict
            );
            for line in details.lines() {
                let trimmed_end = line.trim_end();
                if !trimmed_end.trim().is_empty() {
                    let formatted = format_terminal_markdown(trimmed_end, context.global_id);
                    if !formatted.is_empty() {
                        println!("{formatted}");
                    }
                }
            }
            println!();
        }
        return true; // Always suppress raw JSON finding from generic console output
    }
    false
}
