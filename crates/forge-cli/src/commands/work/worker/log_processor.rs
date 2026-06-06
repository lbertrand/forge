use crate::commands::work::utils::{contains_status_code, timestamp};
use std::io::Write;

pub fn process_log_line(
    line: &str,
    log_file: &mut Option<std::fs::File>,
    agent_tag: &str,
    global_id: &str,
    suppressing_error: &mut bool,
    critical_error: &mut Option<String>,
    last_line: &mut Option<String>,
) {
    if let Some(f) = log_file.as_mut() {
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
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    // Strip glog-style prefix if present (e.g., E0605 21:10:18.368523 25743 log.go:398])
    let mut cleaned_line = trimmed;
    if (trimmed.starts_with('I')
        || trimmed.starts_with('W')
        || trimmed.starts_with('E')
        || trimmed.starts_with('F'))
        && trimmed.len() > 5
        && trimmed.as_bytes()[1..5].iter().all(|b| b.is_ascii_digit())
        && trimmed.as_bytes()[5] == b' '
        && let Some(idx) = trimmed.find(']')
    {
        cleaned_line = trimmed[idx + 1..].trim();
    }

    if (cleaned_line.contains("Retrying with backoff...") && cleaned_line.contains("GaxiosError:"))
        || (cleaned_line.contains("TerminalQuotaError:")
            || cleaned_line.contains("QUOTA_EXHAUSTED"))
    {
        *suppressing_error = true;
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

        if critical_error.is_none() {
            *critical_error = Some(summary.clone());
        }

        if last_line.as_deref() != Some(&summary) {
            println!(
                "[{}] [{}] [{}] {}",
                timestamp(),
                agent_tag,
                global_id,
                summary
            );
            *last_line = Some(summary);
        }
        return;
    }

    if *suppressing_error {
        let is_error_dump = line.starts_with(' ')
            || trimmed.starts_with('}')
            || trimmed.starts_with(']')
            || trimmed.starts_with('{')
            || trimmed.starts_with('[')
            || trimmed.starts_with('"')
            || trimmed.starts_with('\'')
            || trimmed.starts_with("config:")
            || trimmed.starts_with("response:")
            || trimmed.starts_with("error:")
            || trimmed.starts_with("status:")
            || trimmed.starts_with("statusText:")
            || trimmed.starts_with("request:")
            || trimmed.starts_with("headers:")
            || trimmed.starts_with("data:")
            || trimmed.starts_with("Symbol(")
            || trimmed.starts_with("retry:")
            || trimmed.starts_with("at ");

        if is_error_dump {
            return;
        } else {
            *suppressing_error = false;
        }
    }

    let lower = cleaned_line.to_lowercase();
    if lower.contains("yolo mode")
        || lower.contains("cached credentials")
        || lower.contains("automatically approved")
        || lower.contains("silent auth")
        || lower.contains("keyring")
        || lower.contains("telemetry propagation")
        || lower.contains("experiments refreshed")
        || lower.contains("oauth: authenticated")
        || lower.contains("backend project id")
        || lower.contains("permissiongrants")
        || lower.contains("synced active project")
        || lower.contains("print mode:")
        || lower.contains("sending message")
        || lower.contains("forwarding user message")
        || lower.contains("plannerresponse")
        || lower.contains("store manager shutting down")
        || lower.contains("stopping conversation stream")
        || lower.contains("language server shutting down")
        || lower.contains("node:internal")
        || lower.contains("task_queues")
        || lower.contains("cache(")
        || lower.contains("singleflight refresh failed")
        || lower.contains("failed to poll")
        || lower.contains("fetchadmincontrols")
        || lower.contains("starting language server")
        || lower.contains("language server will attempt to listen")
        || lower.contains("language server listening on")
        || lower.contains("entering local chrome mode")
        || lower.contains("creating trajectory store manager")
        || lower.contains("auth succeeded, refreshing")
        || lower.contains("state refresh took")
        || lower.contains("initialized server successfully")
        || lower.contains("last check was less than")
        || lower.contains("launching cli mode")
        || lower.contains("failed to resolve geminidir")
        || lower.contains("cli app data directory")
        || lower.contains("creating cli server backend")
        || lower.contains("project: discovered project")
        || lower.contains("project: failed to add project resource")
        || lower.contains("initializing cli store manager")
        || lower.contains("cli settings initialized")
        || lower.contains("cli store manager initialized")
        || lower.contains("applyauthresult:")
        || lower.contains("authprovider")
        || lower.contains("propagating selected model override")
        || lower.contains("auth done received")
        || lower.contains("starting experiment refresh")
        || lower.contains("reloading system slash commands")
        || lower.contains("starting new conversation")
        || lower.contains("creating new cascade trajectory")
        || lower.contains("conversation using project id")
        || lower.contains("created conversation")
        || lower.contains("getconversationdetail")
        || lower.contains("project: switching to conversation")
        || lower.contains("streaming conversation")
        || lower.contains("starting conversation update stream")
        || lower.contains("failed to set auth token")
        || lower.contains("error getting token source")
        || lower.contains("failed to get load code assist response")
        || lower.contains("failed to get oauth token")
        || lower.contains("drip stopped")
    {
        return;
    }

    // Whitelist critical errors to ensure they are visible to the Director even if they follow standard log formats (RE-62)
    let is_quota_error = lower.contains("resource_exhausted")
        || lower.contains("quota reached")
        || lower.contains("quota exceeded")
        || contains_status_code(&lower, "429")
        || lower.contains("individual quota reached");

    let is_auth_error = lower.contains("not logged into antigravity")
        || lower.contains("error getting token source")
        || lower.contains("failed to get oauth token");

    let is_critical_error = is_quota_error || is_auth_error;

    // Quota errors take precedence over auth errors as they are the true root cause if both occur
    if is_quota_error || (is_auth_error && critical_error.is_none()) {
        *critical_error = Some(cleaned_line.to_string());
    }

    // Noise suppression: Catch infrastructure logs, stack traces, and tool confirmation noise (RE-43)
    // RE-62: Generalize .go: noise suppression for AGY
    if !is_critical_error
        && (lower.contains(".go:")
            || lower.contains("v1internal:")
            || lower.contains("trace: 0x")
            || lower.contains("streamgeneratecontent")
            || cleaned_line.starts_with("at ")
            || (line.starts_with(' ') && cleaned_line.starts_with("at "))
            || cleaned_line.contains("auto-approving tool confirmation"))
    {
        return;
    }

    if lower.contains("mcp error") {
        println!(
            "[{}] [{}] [{}] ⚠ MCP Tool Error detected. Check the agent log for specific details.",
            timestamp(),
            agent_tag,
            global_id
        );
    }

    if lower.contains("jsonrpc")
        || lower.contains("v1internal:")
        || lower.contains("trace: 0x")
        || lower.contains("executing tool")
        || (cleaned_line.starts_with("●") && !is_critical_error)
        || ((cleaned_line.starts_with('I')
            || cleaned_line.starts_with('W')
            || cleaned_line.starts_with('E')
            || cleaned_line.starts_with('F'))
            && cleaned_line.len() > 5
            && cleaned_line.as_bytes()[1..5]
                .iter()
                .all(|b| b.is_ascii_digit())
            && cleaned_line.as_bytes()[5] == b' '
            && !is_critical_error)
    {
        return;
    }

    // Elevate JSON verdicts and checkpoints (RE-10)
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
                global_id,
                t,
                verdict
            );
            println!("{}\n", details);
            return;
        }
        // Suppress other JSON finding types (LESSON, STATE_CHANGE) from sysout
        return;
    }

    if cleaned_line.contains("pulse FINISHED")
        || cleaned_line.contains("pulse COMPLETED")
        || cleaned_line.contains("pulse FAILED")
    {
        return;
    }
    if cleaned_line.ends_with("()") && !cleaned_line.contains(' ') {
        return;
    }

    // Deduplication filter for sysout
    if last_line.as_deref() == Some(cleaned_line) {
        return;
    }

    println!(
        "[{}] [{}] [{}] {}",
        timestamp(),
        agent_tag,
        global_id,
        cleaned_line
    );
    *last_line = Some(cleaned_line.to_string());
}
