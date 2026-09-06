use crate::commands::work::utils::timestamp;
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
use crate::commands::work::worker::log_processor::process_log_line;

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
    let prompt_display = {
        let char_count = prompt_preview.chars().count();
        if char_count > 100 {
            let prefix: String = prompt_preview.chars().take(100).collect();
            format!("{prefix}...")
        } else {
            prompt_preview.to_string()
        }
    };

    // Build a display string of arguments, replacing the full prompt with the preview
    let mut display_args = Vec::new();
    let mut prompt_replaced = false;
    for arg in args {
        if (arg == prompt || arg == "-") && !prompt_replaced {
            prompt_replaced = true;
            if prompt_display.ends_with("...") {
                display_args.push(format!("\"{prompt_display}\""));
            } else {
                display_args.push(format!("\"{prompt_display} ...\""));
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

    if config.is_interactive {
        println!(
            "[{}] [GOVERNOR] [{}] Interactive {} session starting (awaiting AI response...)",
            timestamp(),
            gid_display,
            agent_tag
        );
        let _ = std::io::stdout().flush();
    }

    if let Some(f) = log_file.as_mut() {
        let _ = writeln!(f, "--- AGENT PROMPT ---\n{prompt}\n--------------------");
    }

    let mut agent_process = executor.start(config.clone()).await?;
    let _guard = ProcessGuard(agent_process.pgid);

    if config.is_interactive {
        let status_res = agent_process.exit_status.await;
        let status = match status_res {
            Ok(Ok(s)) => s,
            Ok(Err(_)) | Err(_) => {
                println!(
                    "[{}] [{}] [{}] Interactive session ended.",
                    timestamp(),
                    agent_tag,
                    gid_display
                );
                return Ok(());
            }
        };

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
        }
        if let Some(f) = log_file.as_mut() {
            let _ = writeln!(
                f,
                "[{}] pulse FAILED (Interactive session exited with status: {})",
                timestamp(),
                status
            );
        }
        return Err(anyhow::anyhow!(
            "{agent_tag} interactive session exited with status: {status}"
        ));
    }

    let mut stdout_reader = agent_process.stdout.take().map(AsyncBufReadExt::lines);
    let mut stderr_reader = agent_process.stderr.take().map(AsyncBufReadExt::lines);
    let mut exit_status_rx = agent_process.exit_status;

    let timeout_seconds = config
        .pulse_timeout_seconds
        .or_else(|| config.timeout_minutes.map(|m| m * 60))
        .unwrap_or(60 * 60);
    let timeout_duration = Duration::from_secs(timeout_seconds);

    let silence_seconds = config.silence_timeout_seconds.unwrap_or(20 * 60);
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
                        let mut stream_ctx = crate::commands::work::worker::stream_processor::StreamContext {
                            agent_tag: &agent_tag,
                            global_id: gid_display,
                            critical_error: &mut critical_error,
                            last_line: &mut last_line,
                        };
                        if !crate::commands::work::worker::stream_processor::process_stream_line(&l, &mut log_file, &mut stream_ctx) {
                            process_log_line(&l, &mut None, &agent_tag, gid_display, &mut suppressing_error, &mut critical_error, &mut last_line);
                        }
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
                        let mut stream_ctx = crate::commands::work::worker::stream_processor::StreamContext {
                            agent_tag: &agent_tag,
                            global_id: gid_display,
                            critical_error: &mut critical_error,
                            last_line: &mut last_line,
                        };
                        if !crate::commands::work::worker::stream_processor::process_stream_line(&l, &mut log_file, &mut stream_ctx) {
                            process_log_line(&l, &mut None, &agent_tag, gid_display, &mut suppressing_error, &mut critical_error, &mut last_line);
                        }
                    }
                    _ => {
                        stderr_done = true;
                    }
                }
            }
            () = tokio::time::sleep(std::cmp::min(
                Duration::from_millis(200),
                std::cmp::min(silence_duration, timeout_duration),
            )) => {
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

            if let Some(ref err) = critical_error {
                let contract_completed = if let Some(gid) = config.global_id {
                    check_agent_contract_completed(config.project_root, gid, config.persona_name)
                } else {
                    false
                };

                if contract_completed {
                    println!(
                        "[{}] [{}] [{}] Subagent completed state contract successfully. Ignoring trailing log warning: {}",
                        timestamp(),
                        agent_tag,
                        gid_display,
                        err
                    );
                } else {
                    // If we have a clear critical error and contract was not completed, treat it as a failure even if exit status is 0 (RE-40)
                    return Err(anyhow::anyhow!("{agent_tag}: {err}"));
                }
            }

            if status.success() {
                println!(
                    "[{}] [{}] [{}] pulse COMPLETED (Duration: {})",
                    timestamp(),
                    agent_tag,
                    gid_display,
                    duration_str
                );
                return Ok(());
            } else {
                let mut msg = format!("{agent_tag} subagent exited with status: {status}");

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
                                && trimmed.as_bytes()[1..5].iter().all(u8::is_ascii_digit)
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
                                || lower.contains("individual quota reached");

                            if is_critical {
                                // Skip retry/attempt lines even in tail
                                if lower.contains("retrying") || lower.contains("attempt") {
                                    return false;
                                }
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
                                || lower.contains("auth done received")
                                || lower.contains("listexperiments")
                                || lower.contains("fetchavailablemodels")
                                || lower.contains("spawned background update process")
                                || lower.contains("userinfo"))
                        })
                        .map(std::string::ToString::to_string)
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

fn check_agent_contract_completed(
    project_root: &std::path::Path,
    global_id: &str,
    persona_name: &str,
) -> bool {
    // Check pulse state
    if let Ok(pulse) = forge_core::registry::TaskPulse::read(project_root, global_id)
        && let Some(ctx) = pulse.context
    {
        if ctx.status == Some(forge_core::registry::TaskStatus::Proposed)
            || ctx.status == Some(forge_core::registry::TaskStatus::Completed)
            || ctx.phase == forge_core::registry::PulsePhase::Proposed
        {
            return true;
        }
        let execution_phase = match persona_name.to_lowercase().as_str() {
            "foreman" => forge_core::registry::PulsePhase::Idle,
            "smith" => forge_core::registry::PulsePhase::Implementation,
            "inspector" => forge_core::registry::PulsePhase::Inspection,
            "auditor" => forge_core::registry::PulsePhase::Audit,
            "chief" => forge_core::registry::PulsePhase::Review,
            _ => forge_core::registry::PulsePhase::Idle,
        };
        if ctx.phase != execution_phase && ctx.phase != forge_core::registry::PulsePhase::Idle {
            return true;
        }
    }

    // Check findings log for PASS verdict
    if let Ok(findings) = forge_core::registry::TaskPulse::read_findings(project_root, global_id)
        && findings.iter().any(|f| {
            f.agent.eq_ignore_ascii_case(persona_name)
                && f.entry_type == forge_core::registry::FindingType::Verdict
                && f.verdict.as_deref() == Some("PASS")
        })
    {
        return true;
    }

    false
}
