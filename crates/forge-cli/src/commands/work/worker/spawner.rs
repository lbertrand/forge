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
    pub specification_id: &'a str,
    pub blueprint_id: &'a str,
    pub persona_name: &'a str,
    pub extra_instruction: Option<&'a str>,
    pub timeout_minutes: Option<u64>,
    pub task_path: Option<&'a Path>,
    pub blueprint_path: Option<&'a Path>,
    pub specification_path: Option<&'a Path>,
    pub vision_path: Option<&'a Path>,
}

pub async fn spawn_agent(
    project_root: &Path,
    config: SpawnConfig<'_>,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let agent_tag = config.persona_name.to_uppercase();

    let audit_dir = config.workspace_path.join("forge/.runtime/audit");
    std::fs::create_dir_all(&audit_dir)?;

    // 1. Generate ephemeral context content for the prompt
    let mut context_content = format!(
        "# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\ntask_id: {}\nblueprint_id: {}\nspecification_id: {}\nglobal_id: {}\n",
        config.task_id, config.blueprint_id, config.specification_id, config.global_id
    );

    context_content.push_str("\n## Semantic Intent (Reasoning Source)\n");
    if let Some(v_path) = config.vision_path
        && let Ok(rel) = v_path.strip_prefix(project_root)
    {
        context_content.push_str(&format!("@{}\n", rel.display()));
    }
    if let Some(s_path) = config.specification_path
        && let Ok(rel) = s_path.strip_prefix(project_root)
    {
        context_content.push_str(&format!("@{}\n", rel.display()));
    }
    if let Some(bp_path) = config.blueprint_path
        && let Ok(rel) = bp_path.strip_prefix(project_root)
    {
        context_content.push_str(&format!("@{}\n", rel.display()));
    }

    if let Some(t_path) = config.task_path
        && let Ok(rel) = t_path.strip_prefix(project_root)
    {
        context_content.push_str(&format!(
            "\n## Technical Definition (Context Only)\n@{}\n",
            rel.display()
        ));
    }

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
            "@{} | ADDITIONAL INSTRUCTION: {} | NOTE: Use Forge Industrial Tools via MCP.\n\n{}",
            rel_agent_md, extra, context_content
        )
    } else {
        format!(
            "@{} | NOTE: Use Forge Industrial Tools via MCP.\n\n{}",
            rel_agent_md, context_content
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
        config.global_id,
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

    let mut stdout_done = false;
    let mut stderr_done = false;

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    return Err(anyhow::anyhow!("Shutdown requested by user"));
                }
            }
            line = stdout_reader.next_line(), if !stdout_done => {
                match line {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file_ref, &agent_tag, config.global_id, &mut suppressing_error);
                    }
                    Ok(None) => {
                        stdout_done = true;
                    }
                    Err(_) => {
                        stdout_done = true;
                    }
                }
            }
            line = stderr_reader.next_line(), if !stderr_done => {
                match line {
                    Ok(Some(l)) => {
                        last_activity = Instant::now();
                        process_log_line(&l, &mut log_file_ref, &agent_tag, config.global_id, &mut suppressing_error);
                    }
                    Ok(None) => {
                        stderr_done = true;
                    },
                    Err(_) => {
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
            status = guard.child.wait() => {
                let duration = start_instant.elapsed();
                let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);

                if *shutdown_rx.borrow() {
                    return Err(anyhow::anyhow!("Shutdown requested by user"));
                }

                match status {
                    Ok(s) if s.success() => {
                        println!("[{}] [{}] [{}] pulse COMPLETED (Duration: {})", timestamp(), agent_tag, config.global_id, duration_str);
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
}

pub fn process_log_line(
    line: &str,
    log_file: &mut std::fs::File,
    agent_tag: &str,
    global_id: &str,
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

pub fn sync_status_from_workspace(
    project_root: &Path,
    workspace_path: &Path,
    task_path: &Path,
    global_id: &str,
    initial_task: &forge_core::registry::Task,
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

    if pulse_json.exists() {
        let mut ws_pulse = forge_core::registry::TaskPulse::read(workspace_path, global_id)?;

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

        // Promote Task Status: Transition based on pulse state
        if let Some(context) = &mut ws_pulse.context {
            if let Some(status) = context.status {
                // If pulse has explicit status, use it
                if status.rank() >= ws_task.status.rank() {
                    ws_task.status = status;
                }
            } else {
                // Fallback to phase-based inference
                let role = context.assigned_role;
                match context.current_phase.to_uppercase().as_str() {
                    "PROPOSED" => {
                        if ws_task.status != forge_core::registry::TaskStatus::Proposed
                            && ws_task.status.rank() < forge_core::registry::TaskStatus::Proposed.rank()
                        {
                            ws_task.status = forge_core::registry::TaskStatus::Proposed;
                        }
                    }
                    "REVIEW" => {
                        if ws_task.status == forge_core::registry::TaskStatus::InProgress
                            || ws_task.status == forge_core::registry::TaskStatus::Ready
                            || ws_task.status == forge_core::registry::TaskStatus::Pending
                        {
                            ws_task.status = forge_core::registry::TaskStatus::Review;
                        }
                    }
                    "VERIFICATION" | "IMPLEMENTATION" | "PLANNING" => {
                        // If assigned to SMITH or INSPECTOR, allow "downgrade" from REVIEW to READY/IN_PROGRESS
                        if ws_task.status == forge_core::registry::TaskStatus::Review {
                            if role == Some(forge_core::registry::AgentRole::Smith) {
                                ws_task.status = forge_core::registry::TaskStatus::Ready;
                            }
                        } else if ws_task.status == forge_core::registry::TaskStatus::Ready
                            || ws_task.status == forge_core::registry::TaskStatus::Pending
                        {
                            ws_task.status = forge_core::registry::TaskStatus::InProgress;
                        }
                    }
                    _ => {}
                }
            }
            // Update pulse context status to match the promoted task status
            context.status = Some(ws_task.status);
        }

        ws_pulse.write(project_root, global_id)?;
    }

    // RESOLVE STATUS CONFLICTS
    // 1. If agent used MCP tools to update main registry, main_task.status != initial_task.status.
    // 2. If agent updated workspace file directly, ws_task.status != initial_task.status.

    if ws_task.status != initial_task.status {
        // Workspace changed (Agent updated file directly or used workspace-aware tool)
        // Trust workspace as it contains the agent's intent.
    } else if main_task.status != initial_task.status {
        // Main registry changed via MCP, but workspace is stale.
        // Sync main status TO workspace task so we don't revert it.
        ws_task.status = main_task.status;
    } else {
        // Neither changed status, keep current ws_task.status (which is same as initial)
    }

    // Final safety: Never allow a stale workspace to revert a terminal state unless explicitly changed by agent
    // Also, never allow reverting a terminal state back to an active state.
    let mut main_wins = false;
    if main_task.status.rank() > ws_task.status.rank() {
        use forge_core::pure::task_machine::TaskStatus;
        let is_terminal = matches!(main_task.status, TaskStatus::Completed | TaskStatus::DeadLetter | TaskStatus::Deprecated);
        let was_active = matches!(ws_task.status, TaskStatus::Pending | TaskStatus::Ready | TaskStatus::InProgress | TaskStatus::Review | TaskStatus::Proposed | TaskStatus::Approved | TaskStatus::Stuck);
        
        if is_terminal && was_active {
            ws_task.status = main_task.status;
            main_wins = true;
        } else if ws_task.status == initial_task.status {
            ws_task.status = main_task.status;
            main_wins = true;
        }
    }

    if main_wins {
        // If main repo status won, we MUST update the pulse file too before writing back
        if let Ok(mut pulse) = forge_core::registry::TaskPulse::read(project_root, global_id) {
            if let Some(ctx) = &mut pulse.context {
                ctx.status = Some(ws_task.status);
                let _ = pulse.write(project_root, global_id);
            }
        }
    }

    forge_core::registry::write_task(task_path, &ws_task, Some(global_id))?;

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
