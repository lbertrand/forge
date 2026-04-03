use crate::commands::work::utils::timestamp;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncBufReadExt;
use tokio::time::Instant;

pub struct SpawnConfig<'a> {
    pub workspace_path: &'a Path,
    pub task_id: &'a str,
    pub global_id: &'a str,
    pub persona_name: &'a str,
    pub extra_instruction: Option<&'a str>,
    pub timeout_minutes: Option<u64>,
    pub task_path: Option<&'a Path>,
    pub blueprint_manifest: Option<&'a Path>,
    pub blueprint_path: Option<&'a Path>,
    pub specification_path: Option<&'a Path>,
    pub vision_path: Option<&'a Path>,
}

pub async fn spawn_agent(project_root: &Path, config: SpawnConfig<'_>) -> Result<()> {
    let agent_tag = config.persona_name.to_uppercase();

    let audit_dir = config.workspace_path.join("forge/.runtime/audit");
    std::fs::create_dir_all(&audit_dir)?;

    // 1. Generate ephemeral CONTEXT.md in workspace
    let runtime_dir = config.workspace_path.join("forge/.runtime");
    std::fs::create_dir_all(&runtime_dir)?;
    let context_file_path = runtime_dir.join("CONTEXT.md");

    let mut context_content = format!(
        "# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\ntask_id: {}\nglobal_id: {}\n",
        config.task_id, config.global_id
    );

    let blueprint_id = config.task_id.split('-').next().unwrap_or_default();
    context_content.push_str(&format!("blueprint_id: {}\n", blueprint_id));

    if let Some(s_path) = config.specification_path {
        if let Ok(rel) = s_path.strip_prefix(project_root) {
            let spec_id = if let Some(stem) = rel.file_stem().and_then(|s| s.to_str()) {
                if stem == "specification" {
                    // Hierarchical: use parent dir name
                    rel.parent()
                        .and_then(|p| p.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or(stem)
                } else {
                    stem.split('_').next().unwrap_or(stem)
                }
            } else {
                "UNKNOWN"
            };
            context_content.push_str(&format!("specification_id: {}\n", spec_id));
        }
    }

    context_content.push_str("\n## Semantic Intent (Reasoning Source)\n");
    if let Some(v_path) = config.vision_path {
        if let Ok(rel) = v_path.strip_prefix(project_root) {
            context_content.push_str(&format!("@{}\n", rel.display()));
        }
    }
    if let Some(s_path) = config.specification_path {
        if let Ok(rel) = s_path.strip_prefix(project_root) {
            context_content.push_str(&format!("@{}\n", rel.display()));
        }
    }
    if let Some(bp_path) = config.blueprint_path {
        if let Ok(rel) = bp_path.strip_prefix(project_root) {
            context_content.push_str(&format!("@{}\n", rel.display()));
        }
    }

    if let Some(t_path) = config.task_path {
        if let Ok(rel) = t_path.strip_prefix(project_root) {
            context_content.push_str(&format!("\n## Technical Definition (Context Only)\n@{}\n", rel.display()));
        }
    }

    std::fs::write(&context_file_path, context_content)?;

    let log_path = audit_dir.join(format!(
        "agent_{}_{}.log",
        config.persona_name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));

    let log_file = std::fs::File::create(&log_path)?;
    let start_instant = Instant::now();

    let gemini_bin = std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());

    // Use relative path for @ referencing as gemini CLI handles it better
    let rel_agent_md = format!("forge/assets/agents/{}.md", config.persona_name);

    let prompt = if let Some(extra) = config.extra_instruction {
        format!(
            "@{} | ADDITIONAL INSTRUCTION: {} | NOTE: Use Forge Industrial Tools via MCP. Refer to CONTEXT.md for IDs and Paths.",
            rel_agent_md, extra
        )
    } else {
        format!(
            "@{} | NOTE: Use Forge Industrial Tools via MCP. Refer to CONTEXT.md for IDs and Paths.",
            rel_agent_md
        )
    };

    let mut cmd = tokio::process::Command::new(&gemini_bin);
    cmd.kill_on_drop(true)
        .current_dir(config.workspace_path)
        .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase());

    // Parse FORGE_MODEL if set
    let forge_model = std::env::var("FORGE_MODEL").ok();

    println!(
        "[{}] [GOVERNOR] [{}] COMMAND: {}{} -p \"{}\" -y",
        timestamp(),
        config.task_id,
        gemini_bin,
        if let Some(ref model) = forge_model {
            format!(" -m {}", model)
        } else {
            "".to_string()
        },
        prompt
    );

    if let Some(model) = forge_model {
        cmd.arg("-m").arg(model);
    }

    cmd.arg("-p")
        .arg(&prompt)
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
        .unwrap_or(config.timeout_minutes.unwrap_or(60) * 60);
    let timeout_duration = Duration::from_secs(timeout_seconds);

    let silence_seconds = std::env::var("FORGE_SILENCE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20 * 60);
    let silence_duration = Duration::from_secs(silence_seconds);
    let mut last_activity = Instant::now();

    let mut watched_logs: HashMap<PathBuf, u64> = HashMap::new();
    let mut log_file_ref = log_file;
    let mut suppressing_error = false;

    loop {
        tokio::select! {
            line = stdout_reader.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file_ref, &agent_tag, config.task_id, &mut suppressing_error);
                    }
                    Ok(None) => break,
                    Err(_) => break,
                }
            }
            line = stderr_reader.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file_ref, &agent_tag, config.task_id, &mut suppressing_error);
                    }
                    Ok(None) => {},
                    Err(_) => break,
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
            status = guard.child.wait() => {
                let duration = start_instant.elapsed();
                let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);
                match status {
                    Ok(s) if s.success() => {
                        println!("[{}] [{}] [{}] pulse COMPLETED (Duration: {})", timestamp(), agent_tag, config.task_id, duration_str);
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
            config.task_id,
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

pub fn process_log_line(
    line: &str,
    log_file: &mut std::fs::File,
    agent_tag: &str,
    task_id: &str,
    suppressing_error: &mut bool,
) {
    use std::io::Write;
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
            task_id,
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
        task_id,
        trimmed
    );
}

pub fn sync_status_from_workspace(
    project_root: &Path,
    workspace_path: &Path,
    task_path: &Path,
    global_id: &str,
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
    let main_task = forge_core::registry::read_task(task_path)?;

    // Sync pulse state and promote findings/review
    let pulse_json = workspace_path.join(format!("forge/.runtime/pulses/{}.json", global_id));
    let pulse_toon = workspace_path.join(format!("forge/.runtime/pulses/{}.toon", global_id));

    let ws_pulse_path = if pulse_toon.exists() {
        Some(pulse_toon)
    } else if pulse_json.exists() {
        Some(pulse_json)
    } else {
        None
    };

    if let Some(_path) = ws_pulse_path {
        let ws_pulse = forge_core::registry::TaskPulse::read(workspace_path, global_id)?;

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

        // Promote Task Status: Transition based on current_phase in pulse state
        if let Some(context) = &ws_pulse.context {
            match context.current_phase.to_uppercase().as_str() {
                "PROPOSED" => {
                    if ws_task.status != forge_core::registry::TaskStatus::Proposed
                        && ws_task.status != forge_core::registry::TaskStatus::Approved
                    {
                        ws_task.status = forge_core::registry::TaskStatus::Proposed;
                    }
                }
                "REVIEW" => {
                    // Only promote to REVIEW if it's not already PROPOSED or terminal (APPROVED)
                    if ws_task.status != forge_core::registry::TaskStatus::Review
                        && ws_task.status != forge_core::registry::TaskStatus::Proposed
                        && ws_task.status != forge_core::registry::TaskStatus::Approved
                    {
                        ws_task.status = forge_core::registry::TaskStatus::Review;
                    }
                }
                "VERIFICATION" | "IMPLEMENTATION" => {
                    if ws_task.status == forge_core::registry::TaskStatus::Ready {
                        ws_task.status = forge_core::registry::TaskStatus::InProgress;
                    }
                }
                _ => {}
            }
        }

        ws_pulse.write(project_root, global_id)?;
    }

    // CRITICAL: Preserve status if main registry is ahead of workspace view
    // (e.g. an agent used MCP write_task to set APPROVED, but didn't update local workspace JSON)
    if main_task.status == forge_core::registry::TaskStatus::Approved {
        ws_task.status = forge_core::registry::TaskStatus::Approved;
    } else if main_task.status == forge_core::registry::TaskStatus::Proposed
        && ws_task.status != forge_core::registry::TaskStatus::Approved
    {
        ws_task.status = forge_core::registry::TaskStatus::Proposed;
    } else if main_task.status == forge_core::registry::TaskStatus::Review
        && ws_task.status != forge_core::registry::TaskStatus::Proposed
        && ws_task.status != forge_core::registry::TaskStatus::Approved
    {
        ws_task.status = forge_core::registry::TaskStatus::Review;
    }

    forge_core::registry::write_task(task_path, &ws_task)?;

    // Sync audit log (append)
    let rel_audit_path = Path::new("forge/.runtime/audit/audit.log");
    let ws_audit_path = workspace_path.join(rel_audit_path);
    let project_audit_path = project_root.join(rel_audit_path);

    if ws_audit_path.exists()
        && let Some(parent) = project_audit_path.parent()
    {
        std::fs::create_dir_all(parent)?;
        let mut ws_file = std::fs::File::open(&ws_audit_path)?;
        let mut project_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&project_audit_path)?;
        std::io::copy(&mut ws_file, &mut project_file)?;
    }

    // Sync crisis dashboard (if any)
    let rel_crisis_path = Path::new("forge/.runtime/crisis").join(format!("{}.md", global_id));
    let ws_crisis_path = workspace_path.join(&rel_crisis_path);
    let project_crisis_path = project_root.join(&rel_crisis_path);

    if ws_crisis_path.exists()
        && let Some(parent) = project_crisis_path.parent()
    {
        std::fs::create_dir_all(parent)?;
        std::fs::copy(&ws_crisis_path, &project_crisis_path)?;
    }

    Ok(())
}
