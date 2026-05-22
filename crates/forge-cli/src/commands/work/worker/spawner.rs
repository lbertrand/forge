use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::executor::{AgentExecutor, SpawnConfig};
use anyhow::Result;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::AsyncBufReadExt;
use tokio::time::Instant;

pub fn process_log_line(
    line: &str,
    log_file: &mut std::fs::File,
    agent_tag: &str,
    global_id: &str,
    suppressing_error: &mut bool,
) {
    let _ = writeln!(log_file, "{}", line);
    let _ = log_file.flush();
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    if trimmed.contains("Retrying with backoff...") && trimmed.contains("GaxiosError:") {
        *suppressing_error = true;
        let summary = line.split("GaxiosError:").next().unwrap_or(line).trim();
        println!(
            "[{}] [{}] [{}] {}",
            timestamp(),
            agent_tag,
            global_id,
            summary
        );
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
            || trimmed.starts_with("retry:");

        if is_error_dump {
            return;
        } else {
            *suppressing_error = false;
        }
    }

    let lower = trimmed.to_lowercase();
    if lower.contains("yolo mode")
        || lower.contains("cached credentials")
        || lower.contains("automatically approved")
    {
        return;
    }
    if lower.contains("jsonrpc") || lower.contains("executing tool") || trimmed.starts_with("●") {
        return;
    }
    if trimmed.contains("pulse FINISHED")
        || trimmed.contains("pulse COMPLETED")
        || trimmed.contains("pulse FAILED")
    {
        return;
    }
    if trimmed.ends_with("()") && !trimmed.contains(' ') {
        return;
    }
    println!(
        "[{}] [{}] [{}] {}",
        timestamp(),
        agent_tag,
        global_id,
        trimmed
    );
}

#[allow(unexpected_cfgs)]
pub async fn spawn_agent(
    executor: &impl AgentExecutor,
    config: SpawnConfig<'_>,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let agent_tag = config.persona_name.to_uppercase();

    let runtime_dir = config
        .project_root
        .join("forge/.runtime/tasks")
        .join(config.global_id);
    std::fs::create_dir_all(&runtime_dir)?;

    let log_path = runtime_dir.join(format!(
        "agent_{}_{}.log",
        config.persona_name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));

    let log_file = std::fs::File::create(&log_path)?;
    let start_instant = Instant::now();

    // Parse FORGE_MODEL if set for logging
    let forge_model = std::env::var("FORGE_MODEL").ok();
    let gemini_bin = std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());

    let prompt = config.build_prompt();
    let prompt_preview = prompt.lines().next().unwrap_or("");
    let prompt_display = if prompt_preview.len() > 100 {
        format!("{}...", &prompt_preview[..100])
    } else {
        prompt_preview.to_string()
    };

    println!(
        "[{}] [GOVERNOR] [{}] COMMAND: {} --skip-trust{} -p \"{}\" ...",
        timestamp(),
        config.global_id,
        gemini_bin,
        if let Some(ref model) = forge_model {
            format!(" -m {}", model)
        } else {
            "".to_string()
        },
        prompt_display
    );

    let mut log_file_ref = log_file;
    let _ = writeln!(
        log_file_ref,
        "--- AGENT PROMPT ---\n{}\n--------------------",
        prompt
    );

    let mut agent_process = executor.start(config.clone()).await?;

    if config.is_interactive {
        let status = agent_process.exit_status.await??;
        if status.success() {
            let _ = writeln!(
                log_file_ref,
                "[{}] pulse COMPLETED (Interactive session concluded)",
                timestamp()
            );
            println!(
                "[{}] [{}] [{}] pulse COMPLETED (Interactive session concluded)",
                timestamp(),
                agent_tag,
                config.global_id
            );
            return Ok(());
        } else {
            let _ = writeln!(
                log_file_ref,
                "[{}] pulse FAILED (Interactive session exited with status: {})",
                timestamp(),
                status
            );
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
                        process_log_line(&l, &mut log_file_ref, &agent_tag, config.global_id, &mut suppressing_error);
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
                        process_log_line(&l, &mut log_file_ref, &agent_tag, config.global_id, &mut suppressing_error);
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

            if status.success() {
                println!(
                    "[{}] [{}] [{}] pulse COMPLETED (Duration: {})",
                    timestamp(),
                    agent_tag,
                    config.global_id,
                    duration_str
                );
                return Ok(());
            } else {
                let mut msg = format!("{} subagent exited with status: {}", agent_tag, status);
                if let Ok(content) = std::fs::read_to_string(&log_path) {
                    let tail = content
                        .chars()
                        .rev()
                        .take(2000)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>();
                    msg.push_str(&format!("\nTail:\n{}", tail));
                }
                return Err(anyhow::anyhow!(msg));
            }
        }
    }
}
