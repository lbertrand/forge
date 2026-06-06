use crate::commands::work::utils::{contains_status_code, timestamp};
use crate::commands::work::worker::executor::{AgentExecutor, SpawnConfig};
use anyhow::Result;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::AsyncBufReadExt;
use tokio::time::Instant;

struct ProcessGuard(Option<i32>);
impl Drop for ProcessGuard {
    fn drop(&mut self) {
        if let Some(pgid) = self.0 {
            let _ = forge_core::process_manager::ProcessManager::kill_group(pgid);
        }
    }
}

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

#[allow(unexpected_cfgs)]
pub async fn spawn_agent(
    executor: &impl AgentExecutor,
    config: SpawnConfig<'_>,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let agent_tag = config.persona_name.to_uppercase();
    let gid_display = config.global_id.unwrap_or("FORGE");
    let provider = crate::commands::work::worker::executor::CLIProvider::discover();

    let mut log_path_val = None;
    let mut log_file = if let Some(gid) = config.global_id {
        let runtime_dir = config.project_root.join("forge/_runtime/tasks").join(gid);
        std::fs::create_dir_all(&runtime_dir)?;

        let log_path = runtime_dir.join(format!(
            "agent_{}_{}.log",
            config.persona_name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
        ));
        log_path_val = Some(log_path.clone());

        Some(std::fs::File::create(&log_path)?)
    } else {
        None
    };

    let start_instant = Instant::now();

    let bin_name = provider.bin_path();
    let args = executor.args(&config);

    let prompt = config.build_prompt(&provider);
    let prompt_preview = prompt.lines().next().unwrap_or("");
    let prompt_display = if prompt_preview.len() > 100 {
        format!("{}...", &prompt_preview[..100])
    } else {
        prompt_preview.to_string()
    };

    // Build a display string of arguments, replacing the full prompt with the preview
    let mut display_args = Vec::new();
    let mut prompt_replaced = false;
    for arg in args {
        if (arg == prompt || arg == "-") && !prompt_replaced {
            prompt_replaced = true;
            if prompt_display.ends_with("...") {
                display_args.push(format!("\"{}\"", prompt_display));
            } else {
                display_args.push(format!("\"{} ...\"", prompt_display));
            }
        } else {
            display_args.push(arg);
        }
    }

    println!(
        "[{}] [GOVERNOR] [{}] COMMAND: {} {}",
        timestamp(),
        gid_display,
        bin_name,
        display_args.join(" ")
    );

    if let Some(f) = log_file.as_mut() {
        let _ = writeln!(f, "--- AGENT PROMPT ---\n{}\n--------------------", prompt);
    }

    let mut agent_process = executor.start(config.clone()).await?;
    let _guard = ProcessGuard(agent_process.pgid);

    if config.is_interactive {
        let status = agent_process.exit_status.await??;
        if status.success() {
            if let Some(f) = log_file.as_mut() {
                let _ = writeln!(
                    f,
                    "[{}] pulse COMPLETED (Interactive session concluded)",
                    timestamp()
                );
            }
            println!(
                "[{}] [{}] [{}] pulse COMPLETED (Interactive session concluded)",
                timestamp(),
                agent_tag,
                gid_display
            );
            return Ok(());
        } else {
            if let Some(f) = log_file.as_mut() {
                let _ = writeln!(
                    f,
                    "[{}] pulse FAILED (Interactive session exited with status: {})",
                    timestamp(),
                    status
                );
            }
            return Err(anyhow::anyhow!(
                "{} interactive session exited with status: {}",
                agent_tag,
                status
            ));
        }
    }

    let mut stdout_reader = agent_process.stdout.take().map(|s| s.lines());
    let mut stderr_reader = agent_process.stderr.take().map(|s| s.lines());
    let mut exit_status_rx = agent_process.exit_status;

    let timeout_seconds = std::env::var("FORGE_PULSE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(config.timeout_minutes.unwrap_or(60) * 60);
    let timeout_duration = Duration::from_secs(timeout_seconds);

    let silence_seconds = std::env::var("FORGE_SILENCE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20 * 60);
    let silence_duration = Duration::from_secs(silence_seconds);
    let mut last_activity = Instant::now();

    let mut watched_logs: HashMap<PathBuf, u64> = HashMap::new();
    let mut suppressing_error = false;
    let mut critical_error: Option<String> = None;
    let mut last_line: Option<String> = None;

    let mut stdout_done = false;
    let mut stderr_done = false;

    let mut child_status = None;

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    return Err(anyhow::anyhow!("Shutdown requested by user"));
                }
            }
            line_res = async {
                if let Some(ref mut r) = stdout_reader {
                    r.next_line().await
                } else {
                    Ok(None)
                }
            }, if !stdout_done => {
                match line_res {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file, &agent_tag, gid_display, &mut suppressing_error, &mut critical_error, &mut last_line);
                    }
                    _ => {
                        stdout_done = true;
                    }
                }
            }
            line_res = async {
                if let Some(ref mut r) = stderr_reader {
                    r.next_line().await
                } else {
                    Ok(None)
                }
            }, if !stderr_done => {
                match line_res {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file, &agent_tag, gid_display, &mut suppressing_error, &mut critical_error, &mut last_line);
                    }
                    _ => {
                        stderr_done = true;
                    }
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(5)) => {
                // Check if any log files in the workspace have changed
                if let Ok(entries) = std::fs::read_dir(config.workspace_path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file()
                            && path.extension().and_then(|s| s.to_str()) == Some("log")
                            && let Ok(metadata) = std::fs::metadata(&path)
                        {
                            let new_len = metadata.len();
                            let old_len = *watched_logs.get(&path).unwrap_or(&0);
                            if new_len > old_len {
                                last_activity = Instant::now();
                                watched_logs.insert(path, new_len);
                            }
                        }
                    }
                }

                if last_activity.elapsed() > silence_duration {
                    return Err(anyhow::anyhow!(
                        "{} pulse failed: silence timeout ({}s) exceeded",
                        agent_tag,
                        silence_duration.as_secs()
                    ));
                }
                if start_instant.elapsed() > timeout_duration {
                    return Err(anyhow::anyhow!(
                        "{} pulse failed: hard timed out ({}s)",
                        agent_tag,
                        timeout_duration.as_secs()
                    ));
                }
            }
            status_res = &mut exit_status_rx, if child_status.is_none() => {
                child_status = Some(status_res??);
            }
        }

        if stdout_done
            && stderr_done
            && let Some(status) = child_status
        {
            let duration = start_instant.elapsed();
            let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);

            #[cfg(not(tarpaulin_include))]
            if *shutdown_rx.borrow() {
                return Err(anyhow::anyhow!("Shutdown requested by user"));
            }

            if status.success() && critical_error.is_none() {
                println!(
                    "[{}] [{}] [{}] pulse COMPLETED (Duration: {})",
                    timestamp(),
                    agent_tag,
                    gid_display,
                    duration_str
                );
                return Ok(());
            } else {
                if let Some(ref err) = critical_error {
                    // If we have a clear critical error, skip the tail to keep sysout clean
                    return Err(anyhow::anyhow!("{}: {}", agent_tag, err));
                }

                let mut msg = format!("{} subagent exited with status: {}", agent_tag, status);

                if let Some(path) = log_path_val
                    && let Ok(content) = std::fs::read_to_string(&path)
                {
                    // Filter noise from tail (RE-66 Freshness Horizon)
                    let filtered_lines: Vec<String> = content
                        .lines()
                        .map(|l| {
                            let trimmed = l.trim();
                            // Strip prefix for tail display as well
                            if (trimmed.starts_with('I')
                                || trimmed.starts_with('W')
                                || trimmed.starts_with('E')
                                || trimmed.starts_with('F'))
                                && trimmed.len() > 30
                                && trimmed.as_bytes()[1..5].iter().all(|b| b.is_ascii_digit())
                                && trimmed.as_bytes()[5] == b' '
                                && let Some(idx) = trimmed.find(']')
                            {
                                return trimmed[idx + 1..].trim();
                            }
                            trimmed
                        })
                        .filter(|trimmed| {
                            let lower = trimmed.to_lowercase();
                            let is_critical = lower.contains("resource_exhausted")
                                || lower.contains("quota reached")
                                || lower.contains("quota exceeded")
                                || lower.contains("429")
                                || lower.contains("individual quota reached")
                                || lower.contains("not logged into antigravity")
                                || lower.contains("error getting token source");

                            if is_critical {
                                return true;
                            }

                            // Infrastructure and transient auth filters
                            !(lower.contains(".go:")
                                || lower.contains("server.go:")
                                || lower.contains("v1internal:")
                                || lower.contains("jsonrpc")
                                || lower.contains("error getting token source")
                                || lower.contains("failed to get load code assist response")
                                || lower.contains("failed to get oauth token")
                                || lower.contains("cache(")
                                || lower.contains("singleflight refresh failed")
                                || lower.contains("failed to poll")
                                || lower.contains("initialized server successfully")
                                || lower.contains("synced active project")
                                || lower.contains("auth done received"))
                        })
                        .map(|l| l.to_string())
                        .collect();

                    let tail_count = 30;
                    let tail = if filtered_lines.len() > tail_count {
                        filtered_lines[filtered_lines.len() - tail_count..].join("\n")
                    } else {
                        filtered_lines.join("\n")
                    };
                    msg.push_str(&format!("\nTail from {}:\n{}", path.display(), tail));
                }

                return Err(anyhow::anyhow!(msg));
            }
        }
    }
}
