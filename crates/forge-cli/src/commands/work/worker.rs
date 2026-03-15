use crate::commands::work::crisis::generate_crisis_dashboard;
use crate::commands::work::utils::timestamp;
use anyhow::{Result, anyhow};
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::collections::HashMap;
use std::io::{BufRead, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};
use tokio::io::AsyncBufReadExt;
use tokio::time::Instant;

#[derive(Clone, Copy)]
pub struct TaskPulsePaths<'a> {
    pub cwd: &'a Path,
    pub task_id: &'a str,
    pub task_path: &'a Path,
    pub workspace_path: &'a Path,
}

pub async fn process_ready_task(
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    std::fs::create_dir_all(&workspace_path)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        task_path: &task_path,
        workspace_path: &workspace_path,
    };

    if let Err(e) = try_process_ready_task(paths, &task, &tx).await {
        handle_task_error(paths, e, &tx, "smith", TaskStatus::Ready).await?;
    }

    Ok(())
}

async fn try_process_ready_task(
    paths: TaskPulsePaths<'_>,
    _task: &registry::Task,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Implementation pulse START",
        timestamp(),
        paths.task_id
    ));

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;

    let role = if let Some(context) = &pulse.context {
        if context.failure_count > 0 {
            AgentRole::Inspector
        } else {
            AgentRole::Smith
        }
    } else {
        AgentRole::Smith
    };

    let persona = match role {
        AgentRole::Inspector => "inspector",
        _ => "smith",
    };

    let pulse_timeout = if role == AgentRole::Inspector {
        Some(120)
    } else {
        None
    };

    spawn_agent(
        paths.cwd,
        paths.workspace_path,
        paths.task_id,
        persona,
        None,
        pulse_timeout,
        false,
    )
    .await?;

    sync_status_from_workspace(paths.cwd, paths.workspace_path, paths.task_path)?;

    let updated_task = registry::read_task(paths.task_path)?;
    if updated_task.status == TaskStatus::Ready || updated_task.status == TaskStatus::InProgress {
        if updated_task.status == TaskStatus::InProgress {
            anyhow::bail!("Pulse incomplete: Task remained IN_PROGRESS after execution.");
        } else {
            anyhow::bail!(
                "Pulse finished but baton was not passed (Task remains READY). check agent logs."
            );
        }
    }

    if updated_task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY. Moving to DEAD-LETTER.",
            timestamp(),
            paths.task_id
        ));
        let mut t = updated_task.clone();
        t.status = TaskStatus::DeadLetter;
        registry::write_task(paths.task_path, &t)?;
    }

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Implementation pulse FINISHED (New Status: {})",
        timestamp(),
        paths.task_id,
        updated_task.status
    ));

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    pulse.write(paths.cwd, paths.task_id)?;

    Ok(())
}

pub async fn process_review_task(
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    std::fs::create_dir_all(&workspace_path)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        task_path: &task_path,
        workspace_path: &workspace_path,
    };

    if let Err(e) = try_process_review_task(paths, &task, &tx).await {
        handle_task_error(paths, e, &tx, "chief", TaskStatus::Review).await?;
    }

    Ok(())
}

async fn try_process_review_task(
    paths: TaskPulsePaths<'_>,
    _task: &registry::Task,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        paths.task_id
    ));

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    pulse.write(paths.cwd, paths.task_id)?;

    spawn_agent(
        paths.cwd,
        paths.workspace_path,
        paths.task_id,
        "chief",
        None,
        None,
        false,
    )
    .await?;

    sync_status_from_workspace(paths.cwd, paths.workspace_path, paths.task_path)?;

    let updated_task = registry::read_task(paths.task_path)?;

    if updated_task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review pulse. Moving to DEAD-LETTER.",
            timestamp(),
            paths.task_id
        ));
        let mut t = updated_task.clone();
        t.status = TaskStatus::DeadLetter;
        registry::write_task(paths.task_path, &t)?;
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {})",
            timestamp(),
            paths.task_id,
            updated_task.status
        ));

        if updated_task.status == TaskStatus::Review {
            anyhow::bail!(
                "Review pulse finished but baton was not passed (Task remains in REVIEW)."
            );
        }
    }

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    pulse.write(paths.cwd, paths.task_id)?;

    Ok(())
}

pub async fn spawn_agent(
    project_root: &Path,
    workspace_path: &Path,
    task_id: &str,
    persona_name: &str,
    _extra_instruction: Option<&str>,
    timeout_minutes: Option<u64>,
    _fresh_context: bool,
) -> Result<()> {
    let agent_md_path = std::fs::canonicalize(
        project_root
            .join("forge/assets/agents")
            .join(format!("{}.md", persona_name)),
    )?;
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

    println!(
        "[{}] [GOVERNOR] [{}] DELEGATING to {}...",
        timestamp(),
        task_id,
        agent_tag
    );

    let gemini_bin = std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());
    let mut cmd = tokio::process::Command::new(&gemini_bin);

    cmd.current_dir(workspace_path)
        .env("FORGE_TASK_ID", task_id)
        .env("FORGE_WORKSPACE", workspace_path)
        .arg("--spec")
        .arg(agent_md_path)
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
                    return Err(anyhow!("{} subagent silence timeout (No output for {} minutes)", persona_name, silence_duration.as_secs() / 60));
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

pub(crate) fn process_log_line(
    line: &str,
    log_file: &mut std::fs::File,
    agent_tag: &str,
    task_id: &str,
) {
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

pub async fn handle_task_error(
    paths: TaskPulsePaths<'_>,
    error: anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    agent_name: &str,
    fallback_status: TaskStatus,
) -> Result<()> {
    let mut updated_task = match registry::read_task(paths.task_path) {
        Ok(t) => t,
        Err(_) => return Err(error),
    };

    let mut pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    let mut context = pulse.context.clone().unwrap_or_default();
    let mut last_error = context.last_error.clone().unwrap_or_default();
    last_error.agent = agent_name.to_string();
    last_error.message = error.to_string();
    last_error.retry_count += 1;
    last_error.timestamp_secs = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let failure_count = last_error.retry_count;
    context.last_error = Some(last_error);
    context.failure_count = failure_count;
    pulse.context = Some(context);

    if failure_count >= 3 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task has failed {} times. Moving to STUCK.",
            timestamp(),
            paths.task_id,
            failure_count
        ));
        updated_task.status = TaskStatus::Stuck;

        if let (true, Ok(dashboard_path)) = (
            paths.workspace_path.exists(),
            generate_crisis_dashboard(paths.cwd, paths.workspace_path, &updated_task, &pulse),
        ) {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Crisis Dashboard generated at {}",
                timestamp(),
                paths.task_id,
                dashboard_path.display()
            ));
            let instruction = format!(
                "CRISIS DIALOGUE: Task {} is STUCK. Review the Crisis Dashboard at {} and perform a Downward Planning Pass.",
                paths.task_id,
                dashboard_path.display()
            );
            let _ = spawn_agent(
                paths.cwd,
                paths.workspace_path,
                paths.task_id,
                "planner",
                Some(&instruction),
                None,
                false,
            )
            .await;
        }
    } else {
        updated_task.status = fallback_status;
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] IMPLEMENTATION ERROR: {}. Retrying (Attempt {}/3)",
            timestamp(),
            paths.task_id,
            error,
            failure_count
        ));
    }

    registry::write_task(paths.task_path, &updated_task)?;
    pulse.write(paths.cwd, paths.task_id)?;
    Ok(())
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
