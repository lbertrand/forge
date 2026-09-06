use super::LogContext;
use crate::commands::work::utils::timestamp;
use forge_core::pure::error_classification::contains_status_code;

/// Handles quota exhaustion errors and transitions to error suppression mode.
pub fn quota_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    if (cleaned_line.contains("Retrying with backoff...") && cleaned_line.contains("GaxiosError:"))
        || (cleaned_line.contains("TerminalQuotaError:")
            || cleaned_line.contains("QUOTA_EXHAUSTED"))
    {
        *context.suppressing_error = true;
        let summary = if let Some(idx) = cleaned_line.find("TerminalQuotaError:") {
            cleaned_line[idx..].to_string()
        } else if let Some(idx) = cleaned_line.find("QUOTA_EXHAUSTED") {
            cleaned_line[idx..].to_string()
        } else {
            cleaned_line
                .split("GaxiosError:")
                .next()
                .unwrap_or(cleaned_line)
                .trim()
                .to_string()
        };

        let is_retry = cleaned_line.contains("Retrying with backoff...");

        if context.critical_error.is_none() && !is_retry {
            *context.critical_error = Some(summary.clone());
        }

        if context.last_line.as_deref() != Some(&summary) {
            println!(
                "[{}] [{}] [{}] {}",
                timestamp(),
                context.agent_tag,
                context.global_id,
                summary
            );
            *context.last_line = Some(summary);
        }
        return true;
    }
    false
}

/// Suppresses noisy multi-line error dumps when an error is already being tracked.
pub fn error_dump_filter(
    context: &mut LogContext,
    cleaned_line: &str,
    original_line: &str,
) -> bool {
    if !*context.suppressing_error {
        return false;
    }

    let is_dump = original_line.starts_with(' ')
        || cleaned_line.starts_with('}')
        || cleaned_line.starts_with(']')
        || cleaned_line.starts_with('?')
        || cleaned_line.starts_with('{')
        || cleaned_line.starts_with('[')
        || cleaned_line.starts_with('"')
        || cleaned_line.starts_with('\'')
        || cleaned_line.starts_with("config:")
        || cleaned_line.starts_with("response:")
        || cleaned_line.starts_with("error:")
        || cleaned_line.starts_with("status:")
        || cleaned_line.starts_with("statusText:")
        || cleaned_line.starts_with("request:")
        || cleaned_line.starts_with("headers:")
        || cleaned_line.starts_with("data:")
        || cleaned_line.starts_with("Symbol:")
        || cleaned_line.starts_with("retry:")
        || cleaned_line.starts_with("at ");

    if is_dump {
        return true;
    }

    *context.suppressing_error = false;
    false
}

/// Detects critical infrastructure errors (Quota/Auth) to ensure they bypass noise filters.
pub fn critical_error_detector(context: &mut LogContext, cleaned_line: &str) {
    let lower = cleaned_line.to_lowercase();
    let is_quota_error = lower.contains("resource_exhausted")
        || lower.contains("quota reached")
        || lower.contains("quota exceeded")
        || contains_status_code(&lower, "429")
        || lower.contains("individual quota reached");

    // RE-67: Ignore transient auth errors that are immediately followed by silent auth recovery.
    let is_auth_error = lower.contains("failed to get oauth token")
        && !lower.contains("trying silent auth")
        && !lower.contains("authenticated successfully");

    // RE-67: Ignore transient quota errors that are being retried.
    let is_retry = lower.contains("retrying") || lower.contains("backoff");

    if (is_quota_error && !is_retry) || (is_auth_error && context.critical_error.is_none()) {
        *context.critical_error = Some(cleaned_line.to_string());
    }

    context.is_critical = (is_quota_error && !is_retry) || is_auth_error;
}

/// Clears residual critical errors if a definitive success signal is detected.
/// This prevents transient errors during a successful run from triggering false stand-downs (RE-67).
pub fn success_detector(context: &mut LogContext, cleaned_line: &str) {
    let lower = cleaned_line.to_lowercase();
    if (lower.contains("successfully completed")
        || lower.contains("successfully implemented")
        || lower.contains("successfully transitioned")
        || lower.contains("transitioned the task pulse phase")
        || (lower.contains("verdict") && lower.contains("pass"))
        || (lower.contains("\"type\"")
            && lower.contains("\"verdict\"")
            && lower.contains("\"pass\""))
        || lower.contains("verdict: pass")
        || lower.contains("pass verdict"))
        && context.critical_error.is_some()
    {
        *context.critical_error = None;
    }
}

/// Specifically highlights MCP tool errors in the console.
pub fn mcp_error_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
    if cleaned_line.to_lowercase().contains("mcp error") {
        println!(
            "[{}] [{}] [{}] ⚠ MCP Tool Error detected. Check the agent log for specific details.",
            timestamp(),
            context.agent_tag,
            context.global_id
        );
    }
    false
}
