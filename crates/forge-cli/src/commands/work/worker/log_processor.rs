use crate::commands::work::utils::{contains_status_code, timestamp};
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
/// This addresses the untestable monolith violation (RE-28, RE-69).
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
    if filters::quota_filter(&mut context, cleaned_line)
        || filters::error_dump_filter(&mut context, cleaned_line, line)
        || filters::noise_filter(&mut context, cleaned_line)
        || filters::critical_error_detector(&mut context, cleaned_line)
        || filters::infrastructure_noise_filter(&mut context, cleaned_line)
        || filters::mcp_error_filter(&mut context, cleaned_line)
        || filters::verbose_runtime_noise_filter(&mut context, cleaned_line)
        || filters::json_finding_filter(&mut context, cleaned_line)
        || filters::pulse_noise_filter(&mut context, cleaned_line)
        || filters::deduplication_filter(&mut context, cleaned_line)
    {
        return;
    }

    // Emit if not suppressed by any filter
    emit_log_line(&mut context, cleaned_line);
}

fn write_to_log_file(f: &mut std::fs::File, line: &str) {
    let max_line_len = 20_000;
    if line.len() > max_line_len {
        let truncated = format!(
            "{} ... [TRUNCATED {} characters] ... {}",
            &line[..1000],
            line.len() - 2000,
            &line[line.len() - 1000..]
        );
        let _ = writeln!(f, "{}", truncated);
    } else {
        let _ = writeln!(f, "{}", line);
    }
    let _ = f.flush();
}

fn clean_line(trimmed: &str) -> &str {
    // Strip glog-style prefix if present (e.g., E0605 21:10:18.368523 25743 log.go:398])
    if (trimmed.starts_with('I')
        || trimmed.starts_with('W')
        || trimmed.starts_with('E')
        || trimmed.starts_with('F'))
        && trimmed.len() > 5
        && trimmed.as_bytes()[1..5].iter().all(|b| b.is_ascii_digit())
        && trimmed.as_bytes()[5] == b' '
        && let Some(idx) = trimmed.find(']')
    {
        return trimmed[idx + 1..].trim();
    }
    trimmed
}

fn emit_log_line(context: &mut LogContext, cleaned_line: &str) {
    println!(
        "[{}] [{}] [{}] {}",
        timestamp(),
        context.agent_tag,
        context.global_id,
        cleaned_line
    );
    *context.last_line = Some(cleaned_line.to_string());
}

mod filters {
    use super::*;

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

            if context.critical_error.is_none() {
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
    pub fn error_dump_filter(context: &mut LogContext, cleaned_line: &str, original_line: &str) -> bool {
        if !*context.suppressing_error {
            return false;
        }

        let is_dump = original_line.starts_with(' ')
            || cleaned_line.starts_with('}')
            || cleaned_line.starts_with(']')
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

    /// Filters common static noise patterns from the log stream.
    pub fn noise_filter(_context: &mut LogContext, cleaned_line: &str) -> bool {
        let lower = cleaned_line.to_lowercase();
        static NOISE_PATTERNS: &[&str] = &[
            "yolo mode",
            "cached credentials",
            "automatically approved",
            "silent auth",
            "keyring",
            "telemetry propagation",
            "experiments refreshed",
            "oauth: authenticated",
            "backend project id",
            "permissiongrants",
            "synced active project",
            "print mode:",
            "sending message",
            "forwarding user message",
            "plannerresponse",
            "store manager shutting down",
            "stopping conversation stream",
            "language server shutting down",
            "node:internal",
            "task_queues",
            "cache(",
            "singleflight refresh failed",
            "failed to poll",
            "fetchadmincontrols",
            "starting language server",
            "language server will attempt to listen",
            "language server listening on",
            "entering local chrome mode",
            "creating trajectory store manager",
            "auth succeeded, refreshing",
            "state refresh took",
            "initialized server successfully",
            "last check was less than",
            "launching cli mode",
            "failed to resolve geminidir",
            "cli app data directory",
            "creating cli server backend",
            "project: discovered project",
            "project: failed to add project resource",
            "initializing cli store manager",
            "cli settings initialized",
            "cli store manager initialized",
            "applyauthresult:",
            "authprovider",
            "propagating selected model override",
            "auth done received",
            "starting experiment refresh",
            "reloading system slash commands",
            "starting new conversation",
            "creating new cascade trajectory",
            "conversation using project id",
            "created conversation",
            "getconversationdetail",
            "project: switching to conversation",
            "streaming conversation",
            "starting conversation update stream",
            "failed to set auth token",
            "error getting token source",
            "failed to get load code assist response",
            "failed to get oauth token",
            "drip stopped",
        ];

        NOISE_PATTERNS.iter().any(|p| lower.contains(p))
    }

    /// Detects critical infrastructure errors (Quota/Auth) to ensure they bypass noise filters.
    pub fn critical_error_detector(context: &mut LogContext, cleaned_line: &str) -> bool {
        let lower = cleaned_line.to_lowercase();
        let is_quota_error = lower.contains("resource_exhausted")
            || lower.contains("quota reached")
            || lower.contains("quota exceeded")
            || contains_status_code(&lower, "429")
            || lower.contains("individual quota reached");

        let is_auth_error = lower.contains("not logged into antigravity")
            || lower.contains("error getting token source")
            || lower.contains("failed to get oauth token");

        if is_quota_error || (is_auth_error && context.critical_error.is_none()) {
            *context.critical_error = Some(cleaned_line.to_string());
        }

        context.is_critical = is_quota_error || is_auth_error;
        false // Detector never suppresses lines itself
    }

    /// Filters infrastructure-level noise unless a critical error is active.
    pub fn infrastructure_noise_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
        if context.is_critical {
            return false;
        }

        static INFRA_PATTERNS: &[&str] = &[
            ".go:",
            "v1internal:",
            "trace: 0x",
            "streamgeneratecontent",
            "auto-approving tool confirmation",
        ];

        let lower = cleaned_line.to_lowercase();
        INFRA_PATTERNS.iter().any(|p| lower.contains(p)) || cleaned_line.starts_with("at ")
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

    /// Filters verbose runtime noise unless a critical error is active.
    pub fn verbose_runtime_noise_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
        if context.is_critical {
            return false;
        }

        static VERBOSE_PATTERNS: &[&str] = &["jsonrpc", "v1internal:", "trace: 0x", "executing tool"];

        let lower = cleaned_line.to_lowercase();
        if VERBOSE_PATTERNS.iter().any(|p| lower.contains(p)) {
            return true;
        }

        if cleaned_line.starts_with('●') {
            return true;
        }

        // Generic glog-style noise suppression
        if cleaned_line.starts_with('I')
            || cleaned_line.starts_with('W')
            || cleaned_line.starts_with('E')
            || cleaned_line.starts_with('F')
        {
            if cleaned_line.len() > 5
                && cleaned_line.as_bytes()[1..5].iter().all(|b| b.is_ascii_digit())
                && cleaned_line.as_bytes()[5] == b' '
            {
                return true;
            }
        }

        false
    }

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
                println!("{}\n", details);
            }
            return true; // Always suppress raw JSON finding from generic console output
        }
        false
    }

    /// Filters internal pulse lifecycle markers.
    pub fn pulse_noise_filter(_context: &mut LogContext, cleaned_line: &str) -> bool {
        if cleaned_line.contains("pulse FINISHED")
            || cleaned_line.contains("pulse COMPLETED")
            || cleaned_line.contains("pulse FAILED")
        {
            return true;
        }
        if cleaned_line.ends_with("()") && !cleaned_line.contains(' ') {
            return true;
        }
        false
    }

    /// Suppresses duplicate consecutive lines in the console.
    pub fn deduplication_filter(context: &mut LogContext, cleaned_line: &str) -> bool {
        context.last_line.as_deref() == Some(cleaned_line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_clean_line() {
        assert_eq!(clean_line(""), "");
        assert_eq!(clean_line("I0605 21:10:18.368523 25743 log.go:398] Real message"), "Real message");
        assert_eq!(clean_line("E0605 21:10:18.368523 25743 log.go:398] Error message"), "Error message");
        assert_eq!(clean_line("Not a glog line"), "Not a glog line");
        assert_eq!(clean_line("I1234 but no bracket"), "I1234 but no bracket");
    }

    #[test]
    fn test_quota_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(filters::quota_filter(&mut ctx, "TerminalQuotaError: exhausted"));
        assert!(*ctx.suppressing_error);
        assert_eq!(ctx.critical_error.as_deref(), Some("TerminalQuotaError: exhausted"));
    }

    #[test]
    fn test_error_dump_filter() {
        let mut suppressing = true;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(filters::error_dump_filter(&mut ctx, "}", "}"));
        assert!(filters::error_dump_filter(&mut ctx, "some", "  indented"));
        assert!(*ctx.suppressing_error);

        assert!(!filters::error_dump_filter(&mut ctx, "Normal line", "Normal line"));
        assert!(!*ctx.suppressing_error);
    }

    #[test]
    fn test_noise_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(filters::noise_filter(&mut ctx, "cached credentials"));
        assert!(filters::noise_filter(&mut ctx, "YOLO MODE"));
        assert!(!filters::noise_filter(&mut ctx, "Important message"));
    }

    #[test]
    fn test_critical_error_detector() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        filters::critical_error_detector(&mut ctx, "quota exceeded");
        assert!(ctx.is_critical);
        assert_eq!(critical.as_deref(), Some("quota exceeded"));
    }

    #[test]
    fn test_infrastructure_noise_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(filters::infrastructure_noise_filter(&mut ctx, "trace: 0x123"));
        ctx.is_critical = true;
        assert!(!filters::infrastructure_noise_filter(&mut ctx, "trace: 0x123"));
    }

    #[test]
    fn test_verbose_runtime_noise_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(filters::verbose_runtime_noise_filter(&mut ctx, "jsonrpc request"));
        assert!(filters::verbose_runtime_noise_filter(&mut ctx, "● tool"));
        assert!(filters::verbose_runtime_noise_filter(&mut ctx, "I0605 21:10:18.368523 25743 log.go:398] msg"));
    }

    #[test]
    fn test_json_finding_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        let json = r#"{"type":"VERDICT","agent":"SMITH","verdict":"PASS","details":"All good"}"#;
        assert!(filters::json_finding_filter(&mut ctx, json));
        assert!(!filters::json_finding_filter(&mut ctx, "not json"));
    }

    #[test]
    fn test_pulse_noise_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(filters::pulse_noise_filter(&mut ctx, "pulse COMPLETED"));
        assert!(filters::pulse_noise_filter(&mut ctx, "some_fn()"));
    }

    #[test]
    fn test_mcp_error_filter() {
        let mut suppressing = false;
        let mut critical = None;
        let mut last = None;
        let mut ctx = LogContext {
            agent_tag: "TEST",
            global_id: "S1",
            suppressing_error: &mut suppressing,
            critical_error: &mut critical,
            last_line: &mut last,
            is_critical: false,
        };

        assert!(!filters::mcp_error_filter(&mut ctx, "mcp error occurred"));
    }

    #[test]
    fn test_write_to_log_file_truncation() {
        let temp = tempdir().unwrap();
        let log_path = temp.path().join("test.log");
        let mut f = fs::File::create(&log_path).unwrap();

        let long_line = "a".repeat(30_000);
        write_to_log_file(&mut f, &long_line);

        let content = fs::read_to_string(&log_path).unwrap();
        assert!(content.contains("[TRUNCATED"));
        assert!(content.len() < 3000);
    }
}
