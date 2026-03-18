use crate::commands::work::utils::timestamp;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncBufReadExt;
use tokio::time::Instant;

pub async fn spawn_agent(
    _project_root: &Path,
    workspace_path: &Path,
    task_id: &str,
    persona_name: &str,
    _extra_instruction: Option<&str>,
    timeout_minutes: Option<u64>,
    _fresh_context: bool,
    task_path: Option<&Path>,
    blueprint_path: Option<&Path>,
) -> Result<()> {
    let agent_tag = persona_name.to_uppercase();

    let log_path = workspace_path.join(format!(
        "agent_{}_{}.log",
        persona_name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));

    let log_file = std::fs::File::create(&log_path)?;
    let start_instant = Instant::now();

    let gemini_bin = std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());

    println!(
        "[{}] [GOVERNOR] [{}] DELEGATING to {}...",
        timestamp(),
        task_id,
        agent_tag
    );

    // Use relative path for @ referencing as gemini CLI handles it better
    let rel_agent_md = format!("forge/assets/agents/{}.md", persona_name);

    println!(
        "[{}] [GOVERNOR] [{}] COMMAND: FORGE_TASK_ID={} FORGE_WORKSPACE={} {} -p <ENHANCED_PROMPT> -y",
        timestamp(),
        task_id,
        task_id,
        workspace_path.display(),
        gemini_bin
    );

    let mut cmd = tokio::process::Command::new(&gemini_bin);

    let mut paths_context = String::new();
    if let Some(tp) = task_path {
        println!(
            "[{}] [GOVERNOR] [{}] PRIMARY CONTEXT | TASK_FILE: {}",
            timestamp(),
            task_id,
            tp.display()
        );
        paths_context.push_str(&format!("\nTASK_FILE: {}", tp.display()));
    }
    if let Some(bp) = blueprint_path {
        println!(
            "[{}] [GOVERNOR] [{}] PRIMARY CONTEXT | BLUEPRINT_FILE: {}",
            timestamp(),
            task_id,
            bp.display()
        );
        paths_context.push_str(&format!("\nBLUEPRINT_FILE: {}", bp.display()));
    }

    let prompt = if let Some(extra) = _extra_instruction {
        format!(
            "@{}\n\nPRIMARY CONTEXT:{}\n\nADDITIONAL INSTRUCTION: {}\n\nNOTE: You have access to specialized Forge Industrial Tools via MCP. Use them immediately according to your directives.",
            rel_agent_md, paths_context, extra
        )
    } else {
        format!(
            "@{}\n\nPRIMARY CONTEXT:{}\n\nNOTE: You have access to specialized Forge Industrial Tools via MCP. Use them immediately according to your directives.",
            rel_agent_md, paths_context
        )
    };

    cmd.current_dir(workspace_path)
        .env("FORGE_TASK_ID", task_id)
        .env("FORGE_WORKSPACE", workspace_path)
        .arg("-p")
        .arg(prompt)
        .arg("-y")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd.spawn()?;

    struct ChildGuard {
        child: tokio::process::Child,
    }

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.child.start_kill();
        }
    }

    let mut guard = ChildGuard { child };

    let stdout = guard.child.stdout.take().unwrap();
    let stderr = guard.child.stderr.take().unwrap();

    let mut stdout_reader = tokio::io::BufReader::new(stdout).lines();
    let mut stderr_reader = tokio::io::BufReader::new(stderr).lines();

    let timeout_seconds = std::env::var("FORGE_PULSE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(timeout_minutes.unwrap_or(60) * 60);
    let timeout_duration = Duration::from_secs(timeout_seconds);

    let silence_seconds = std::env::var("FORGE_SILENCE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20 * 60);
    let silence_duration = Duration::from_secs(silence_seconds);
    let mut last_activity = Instant::now();

    let mut watched_logs: HashMap<PathBuf, u64> = HashMap::new();
    let mut log_file_ref = log_file;

    loop {
        tokio::select! {
            line = stdout_reader.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file_ref, &agent_tag, task_id);
                    }
                    Ok(None) => break,
                    Err(_) => break,
                }
            }
            line = stderr_reader.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file_ref, &agent_tag, task_id);
                    }
                    Ok(None) => {},
                    Err(_) => break,
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(5)) => {
                // Check if any log files in the workspace have changed
                if let Ok(entries) = std::fs::read_dir(workspace_path) {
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
            status = guard.child.wait() => {
                let duration = start_instant.elapsed();
                let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);
                match status {
                    Ok(s) if s.success() => {
                        println!("[{}] [{}] [{}] pulse COMPLETED (Duration: {})", timestamp(), agent_tag, task_id, duration_str);
                        return Ok(());
                    }
                    Ok(s) => {
                        return Err(anyhow::anyhow!("{} subagent exited with status: {}", agent_tag, s));
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }
    }

    // Ensure the child process is reaped and check its exit status if we didn't return from the loop
    let status = guard.child.wait().await?;
    let duration = start_instant.elapsed();
    let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);

    if status.success() {
        println!(
            "[{}] [{}] [{}] pulse COMPLETED (Duration: {})",
            timestamp(),
            agent_tag,
            task_id,
            duration_str
        );
        Ok(())
    } else {
        Err(anyhow::anyhow!(
            "{} subagent exited with status: {}",
            agent_tag,
            status
        ))
    }
}

pub fn process_log_line(line: &str, log_file: &mut std::fs::File, agent_tag: &str, task_id: &str) {
    use std::io::Write;
    let _ = writeln!(log_file, "{}", line);
    let _ = log_file.flush();
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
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
        task_id,
        trimmed
    );
}

pub fn sync_status_from_workspace(
    project_root: &Path,
    workspace_path: &Path,
    task_path: &Path,
) -> Result<()> {
    let rel_task_path = task_path.strip_prefix(project_root)?;
    let ws_task_path = workspace_path.join(rel_task_path);
    if !ws_task_path.exists() {
        anyhow::bail!(
            "Workspace task file not found at {}",
            ws_task_path.display()
        );
    }
    let mut ws_task = forge_core::registry::read_task(&ws_task_path)?;

    // Sync pulse state and promote findings/review
    let task_id = &ws_task.id;
    let rel_pulse_path = Path::new("forge/.runtime/pulses").join(format!("{}.json", task_id));
    let ws_pulse_path = workspace_path.join(&rel_pulse_path);

    if ws_pulse_path.exists() {
        let ws_pulse = forge_core::registry::TaskPulse::read(workspace_path, task_id)?;

        // Promote Findings: Append new findings from pulse to task if not already present
        for finding in &ws_pulse.findings {
            if !ws_task.findings.contains(finding) {
                ws_task.findings.push(finding.clone());
            }
        }

        // Promote Review Package: Update task review if pulse has one
        if let Some(review) = &ws_pulse.review {
            ws_task.review = Some(review.clone());
        }

        ws_pulse.write(project_root, task_id)?;
    }

    forge_core::registry::write_task(task_path, &ws_task)?;

    // Sync audit log (append)
    let rel_audit_path = Path::new("forge/.runtime/audit/audit.log");
    let ws_audit_path = workspace_path.join(rel_audit_path);
    let project_audit_path = project_root.join(rel_audit_path);

    if ws_audit_path.exists() {
        if let Some(parent) = project_audit_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut ws_file = std::fs::File::open(&ws_audit_path)?;
        let mut project_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&project_audit_path)?;
        std::io::copy(&mut ws_file, &mut project_file)?;
    }

    // Sync crisis dashboard (if any)
    let rel_crisis_path = Path::new("forge/.runtime/crisis").join(format!("{}.md", task_id));
    let ws_crisis_path = workspace_path.join(&rel_crisis_path);
    let project_crisis_path = project_root.join(&rel_crisis_path);

    if ws_crisis_path.exists() {
        if let Some(parent) = project_crisis_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&ws_crisis_path, &project_crisis_path)?;
    }

    Ok(())
}
