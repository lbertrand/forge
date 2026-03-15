use crate::commands::work::utils::timestamp;
use anyhow::{Result, anyhow};
use forge_core::registry;
use std::collections::HashMap;
use std::io::{BufRead, Seek, SeekFrom};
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
        "[{}] [GOVERNOR] [{}] COMMAND: FORGE_TASK_ID={} FORGE_WORKSPACE={} {} -p \"@{}\" -y",
        timestamp(),
        task_id,
        task_id,
        workspace_path.display(),
        gemini_bin,
        rel_agent_md
    );

    let mut cmd = tokio::process::Command::new(&gemini_bin);

    let prompt = if let Some(extra) = _extra_instruction {
        format!("@{}\n\nADDITIONAL INSTRUCTION: {}", rel_agent_md, extra)
    } else {
        format!("@{}", rel_agent_md)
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
    let mut child_guard = ChildGuard { child };

    let stdout = child_guard.child.stdout.take().unwrap();
    let stderr = child_guard.child.stderr.take().unwrap();
    let mut stdout_reader = Some(tokio::io::BufReader::new(stdout).lines());
    let mut stderr_reader = Some(tokio::io::BufReader::new(stderr).lines());
    let mut log_file_clone = log_file.try_clone()?;

    let timeout_seconds = std::env::var("FORGE_PULSE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(timeout_minutes.unwrap_or(60) * 60);
    let timeout_duration = Duration::from_secs(timeout_seconds);

    let silence_seconds = std::env::var("FORGE_SILENCE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10 * 60);
    let silence_duration = Duration::from_secs(silence_seconds);
    let pulse_start = Instant::now();
    let mut last_activity = Instant::now();

    let mut watched_logs: HashMap<PathBuf, u64> = HashMap::new();

    loop {
        tokio::select! {
            line = async {
                if let Some(ref mut r) = stdout_reader {
                    r.next_line().await
                } else {
                    std::future::pending().await
                }
            } => {
                match line {
                    Ok(Some(l)) => {
                        process_log_line(&l, &mut log_file_clone, &agent_tag, task_id);
                        last_activity = Instant::now();
                    }
                    Ok(None) => stdout_reader = None,
                    Err(_) => stdout_reader = None,
                }
            }
            line = async {
                if let Some(ref mut r) = stderr_reader {
                    r.next_line().await
                } else {
                    std::future::pending().await
                }
            } => {
                match line {
                    Ok(Some(l)) => {
                        process_log_line(&l, &mut log_file_clone, &agent_tag, task_id);
                        last_activity = Instant::now();
                    }
                    Ok(None) => stderr_reader = None,
                    Err(_) => stderr_reader = None,
                }
            }
            status = child_guard.child.wait() => {
                let duration = start_instant.elapsed();
                let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);
                match status {
                    Ok(s) if s.success() => {
                        println!("[{}] [{}] [{}] pulse COMPLETED (Duration: {})", timestamp(), agent_tag, task_id, duration_str);
                        return Ok(());
                    }
                    Ok(s) => {
                        println!("[{}] [{}] [{}] pulse FAILED (Status: {}, Duration: {})", timestamp(), agent_tag, task_id, s, duration_str);
                        return Err(anyhow!("{} subagent exited with status: {}", persona_name, s));
                    }
                    Err(e) => {
                        println!("[{}] [GOVERNOR] [{}] ERROR waiting for {}: {}", timestamp(), task_id, agent_tag, e);
                        return Err(anyhow!("Failed to wait for subagent: {}", e));
                    }
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(1)) => {
                let elapsed = pulse_start.elapsed();
                if elapsed >= timeout_duration {
                    let _ = child_guard.child.kill().await;
                    return Err(anyhow!("{} subagent hard timed out after {} minutes", persona_name, timeout_duration.as_secs() / 60));
                }
                if last_activity.elapsed() >= silence_duration {
                    let _ = child_guard.child.kill().await;
                    let secs = silence_duration.as_secs();
                    let timeout_msg = if secs < 60 {
                        format!("{} seconds", secs)
                    } else {
                        format!("{} minutes", secs / 60)
                    };
                    return Err(anyhow!("{} subagent silence timeout (No output for {})", persona_name, timeout_msg));
                }

                if let Ok(entries) = std::fs::read_dir(workspace_path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            if path == log_path { continue; }
                            if name.starts_with("agent_") && (name.ends_with(".log") || name.ends_with("_err.log")) {
                                let offset = watched_logs.entry(path.clone()).or_insert_with(|| {
                                    std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                                });
                                if let Ok((mut file, meta)) = std::fs::File::open(&path).and_then(|f| f.metadata().map(|m| (f, m))) {
                                    let new_len = meta.len();
                                    if new_len > *offset && file.seek(SeekFrom::Start(*offset)).is_ok() {
                                        let reader = std::io::BufReader::new(file);
                                        for line in reader.lines().map_while(Result::ok) {
                                            process_log_line(&line, &mut log_file_clone, &agent_tag, task_id);
                                            last_activity = Instant::now();
                                        }
                                        *offset = new_len;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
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
    let ws_task = registry::read_task(&ws_task_path)?;
    registry::write_task(task_path, &ws_task)?;
    Ok(())
}
