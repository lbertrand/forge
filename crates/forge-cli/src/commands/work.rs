use anyhow::{Result, anyhow};
use forge_core::registry::{self, AgentRole, TaskStatus};
use std::collections::HashMap;
use std::io::{BufRead, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};
use tokio::io::AsyncBufReadExt;
use tokio::task::JoinSet;
use tokio::time::Instant;

use forge_core::pure::graph_solver::DependencyResolver;

fn timestamp() -> String {
    let now = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    format!("{:02}:{:02}:{:02}", hours, mins, secs % 60)
}

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    continuous: bool,
    max_pulses: Option<u32>,
    interactive: bool,
) -> Result<()> {
    let mut pulse_count = 0;

    loop {
        if max_pulses.is_some_and(|max| pulse_count >= max) {
            break;
        }
        pulse_count += 1;

        // 1. Load Registry
        let manifest_path = cwd.join("forge/registry/manifest.json");
        if !manifest_path.exists() {
            return Err(anyhow!(
                "Manifest not found at {}. Run 'forge init' first.",
                manifest_path.display()
            ));
        }

        let _manifest: registry::Manifest = registry::read_manifest(&manifest_path)?;
        let tasks_dir = cwd.join("forge/registry/blueprints");

        // 2. Scan all tasks
        let mut all_tasks = HashMap::new();
        if tasks_dir.exists() {
            for blueprint_entry in std::fs::read_dir(&tasks_dir)? {
                let blueprint_entry = blueprint_entry?;
                let blueprint_tasks_dir = blueprint_entry.path().join("tasks");
                if blueprint_tasks_dir.exists() {
                    for task_entry in std::fs::read_dir(blueprint_tasks_dir)? {
                        let task_entry = task_entry?;
                        let path = task_entry.path();
                        if path.is_file()
                            && path.extension().and_then(|s| s.to_str()) == Some("json")
                        {
                            let task = registry::read_task(&path)?;
                            all_tasks.insert(task.id.clone(), (task, path));
                        }
                    }
                }
            }
        }

        // Automatic Promotion (RE-33)
        let just_tasks: HashMap<String, registry::Task> = all_tasks
            .iter()
            .map(|(id, (t, _))| (id.clone(), t.clone()))
            .collect();
        let promotable_ids = DependencyResolver::identify_promotable_tasks(&just_tasks);
        let mut promoted_count = 0;
        for id in promotable_ids {
            if let Some((task, path)) = all_tasks.get_mut(&id) {
                task.status = TaskStatus::Ready;
                registry::write_task(path, task)?;
                promoted_count += 1;
            }
        }

        if promoted_count > 0 {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Promoted {} tasks to READY.",
                timestamp(),
                promoted_count
            )?;
        }

        // Check for DEAD-LETTER tasks
        for (task, _) in all_tasks.values() {
            if task.status == TaskStatus::DeadLetter {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawning Planner for DEAD-LETTER task.",
                    timestamp(),
                    task.id
                )?;
                escalate_dead_letter(&cwd, task, writer).await?;
                return Ok(());
            }
        }

        // 3. Discover and sort tasks for current pulse
        let tasks_vec: Vec<registry::Task> = all_tasks.values().map(|(t, _)| t.clone()).collect();
        let (review_tasks_sorted, ready_tasks_sorted) =
            DependencyResolver::sort_tasks_for_execution(tasks_vec);

        if review_tasks_sorted.is_empty() && ready_tasks_sorted.is_empty() {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] No READY or REVIEW tasks found. Facility IDLE.",
                timestamp()
            )?;
            break;
        }

        // 4. Interactive Confirmation (unless continuous)
        if !continuous {
            let review_ids: Vec<String> =
                review_tasks_sorted.iter().map(|t| t.id.clone()).collect();
            let ready_ids: Vec<String> = ready_tasks_sorted.iter().map(|t| t.id.clone()).collect();

            if !handle_interactive_pulse(
                writer,
                interactive,
                &review_ids,
                &ready_ids,
                &mut std::io::stdin().lock(),
                false,
            )? {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [SYSTEM] Pulse cancelled by user.",
                    timestamp()
                )?;
                break;
            }
        }

        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Pulse #{} Initiated. Processing {} REVIEW and {} READY tasks.",
            timestamp(),
            pulse_count,
            review_tasks_sorted.len(),
            ready_tasks_sorted.len()
        )?;

        let mut set = JoinSet::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        // 5. Spawn REVIEW Workers
        for task in review_tasks_sorted {
            if let Some((_, path)) = all_tasks.get(&task.id) {
                let task = task.clone();
                let path = path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                set.spawn(async move { process_review_task(cwd, task, path, tx).await });
            }
        }

        // 6. Spawn IMPLEMENTATION Workers
        for task in ready_tasks_sorted {
            if let Some((_, path)) = all_tasks.get(&task.id) {
                let task = task.clone();
                let path = path.clone();
                let cwd = cwd.clone();
                let tx = tx.clone();
                set.spawn(async move { process_ready_task(cwd, task, path, tx).await });
            }
        }

        // Drop the extra tx so rx closes when all workers finish
        drop(tx);

        // 7. Orchestration Loop (Live Logs)
        while let Some(msg) = rx.recv().await {
            writeln!(writer, "{}", msg)?;
            writer.flush()?;
        }

        while let Some(res) = set.join_next().await {
            match res {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => writeln!(
                    writer,
                    "[{}] [GOVERNOR] [ERROR] Task processing failure: {}",
                    timestamp(),
                    e
                )?,
                Err(e) => writeln!(
                    writer,
                    "[{}] [GOVERNOR] [PANIC] Worker panicked: {}",
                    timestamp(),
                    e
                )?,
            }
        }

        // Brief pause to allow any file system synchronization
        tokio::time::sleep(Duration::from_millis(500)).await;

        if !continuous {
            break; // Single pulse in non-continuous mode
        }
    }

    Ok(())
}

fn handle_interactive_pulse<W: Write, R: BufRead>(
    writer: &mut W,
    interactive: bool,
    review: &[String],
    ready: &[String],
    reader: &mut R,
    force_yes: bool,
) -> Result<bool> {
    if !interactive {
        return Ok(true);
    }
    if force_yes {
        return Ok(true);
    }

    writeln!(writer, "\n--- PROPOSED PULSE ---")?;
    if !review.is_empty() {
        writeln!(writer, "REVIEW: {:?}", review)?;
    }
    if !ready.is_empty() {
        writeln!(writer, "READY:  {:?}", ready)?;
    }
    write!(writer, "\nExecute this pulse? [y/N]: ")?;
    writer.flush()?;

    let mut response = String::new();
    reader.read_line(&mut response)?;
    Ok(response.trim().to_lowercase() == "y")
}

async fn process_ready_task(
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

#[derive(Clone, Copy)]
struct TaskPulsePaths<'a> {
    cwd: &'a Path,
    task_id: &'a str,
    task_path: &'a Path,
    workspace_path: &'a Path,
}

async fn try_process_ready_task(
    paths: TaskPulsePaths<'_>,
    task: &registry::Task,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Implementation pulse START",
        timestamp(),
        paths.task_id
    ));

    // 1. Context Check (RE-33): Check for Inspector/Auditor presence if this is a rework
    let role = if let Some(context) = &task.context {
        if context.failure_count > 0 {
            AgentRole::Inspector // Escalated quality mode
        } else {
            AgentRole::Smith
        }
    } else {
        AgentRole::Smith
    };

    // 2. Delegate to Smith or Inspector
    let persona = match role {
        AgentRole::Inspector => "inspector",
        _ => "smith",
    };

    let pulse_timeout = if role == AgentRole::Inspector {
        Some(120) // Give more time for inspection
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

    // 3. Post-Pulse Sync (RE-34)
    sync_status_from_workspace(paths.cwd, paths.workspace_path, paths.task_path)?;

    let updated_task = registry::read_task(paths.task_path)?;
    if updated_task.status == TaskStatus::Ready || updated_task.status == TaskStatus::InProgress {
        // Baton was not passed
        if updated_task.status == TaskStatus::InProgress {
            anyhow::bail!("Pulse incomplete: Task remained IN_PROGRESS after execution.");
        } else {
            anyhow::bail!(
                "Pulse finished but baton was not passed (Task remains READY). check agent logs."
            );
        }
    }

    // 4. Check for DeadLetter verdict in findings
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

    Ok(())
}

async fn handle_task_error(
    paths: TaskPulsePaths<'_>,
    error: anyhow::Error,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    agent_name: &str,
    fallback_status: TaskStatus,
) -> Result<()> {
    let mut updated_task = match registry::read_task(paths.task_path) {
        Ok(t) => t,
        Err(_) => return Err(error), // If we can't even read the task, just return original error
    };

    let mut context = updated_task.context.clone().unwrap_or_default();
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
    updated_task.context = Some(context);

    if failure_count >= 3 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task has failed {} times. Moving to STUCK.",
            timestamp(),
            paths.task_id,
            failure_count
        ));
        updated_task.status = TaskStatus::Stuck;

        // Generate Crisis Dashboard (RE-28)
        // If workspace doesn't exist, we might not be able to generate a full dashboard,
        // but we should still try.
        if paths.workspace_path.exists() {
            match generate_crisis_dashboard(paths.cwd, paths.workspace_path, &updated_task) {
                Ok(dashboard_path) => {
                    let _ = tx.send(format!(
                        "[{}] [GOVERNOR] [{}] Crisis Dashboard generated at {}",
                        timestamp(),
                        paths.task_id,
                        dashboard_path.display()
                    ));
                    // Initiate Crisis Dialogue with Planner (S0003-2.5)
                    let instruction = format!(
                        "CRISIS DIALOGUE: Task {} is STUCK. Review the Crisis Dashboard at {} and perform a Downward Planning Pass to resolve technical blockers.",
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
                        false, // Planner always gets full context
                    )
                    .await;
                }
                Err(e) => {
                    let _ = tx.send(format!(
                        "[{}] [GOVERNOR] [{}] ERROR generating Crisis Dashboard: {}",
                        timestamp(),
                        paths.task_id,
                        e
                    ));
                }
            }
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
    Ok(())
}

async fn escalate_dead_letter<W: Write + Send + 'static>(
    cwd: &Path,
    task: &registry::Task,
    writer: &mut W,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    std::fs::create_dir_all(&workspace_path)?;

    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning Planner for DEAD-LETTER task",
        timestamp(),
        task.id
    )?;

    let instruction = format!(
        "ARCHITECTURAL REVISION REQUIRED: Task {} has been marked as DEAD-LETTER (Logically Impossible). \
        Review the implementation history and requirements, then revise the Blueprint or decompose into alternative tasks.",
        task.id
    );

    spawn_agent(
        cwd,
        &workspace_path,
        &task.id,
        "planner",
        Some(&instruction),
        None,
        false,
    )
    .await?;

    Ok(())
}

fn generate_crisis_dashboard(
    project_root: &Path,
    workspace_path: &Path,
    task: &registry::Task,
) -> anyhow::Result<PathBuf> {
    let crisis_dir = project_root.join("forge/.runtime/crisis");
    std::fs::create_dir_all(&crisis_dir)?;
    let dashboard_path = crisis_dir.join(format!("{}.md", task.id));
    let mut content = format!("# CRISIS DASHBOARD: TASK {}\n\n", task.id);
    let failure_count = task
        .context
        .as_ref()
        .and_then(|c| c.last_error.as_ref())
        .map(|e| e.retry_count)
        .unwrap_or(0);

    content.push_str(&format!(
        "## Status: STUCK ({} failures)\n\n",
        failure_count
    ));
    content.push_str(&format!("## Title: {}\n\n", task.title));

    // 1. Dependency Analysis
    content.push_str("## Dependency Analysis\n");
    content.push_str(&format!("- **Depends on:** {:?}\n", task.depends_on));
    content.push_str(&format!("- **Blocks:** {:?}\n\n", task.blocks));

    // 2. Current Diff
    content.push_str("## Current Implementation State\n");
    let _manager = forge_core::workspace::WorkspaceManager::new(workspace_path);
    let status_output = Command::new("git")
        .arg("-C")
        .arg(workspace_path)
        .args(["status", "--porcelain"])
        .output();

    if let Ok(output) = status_output {
        content.push_str("### Untracked / Modified Files\n```text\n");
        content.push_str(&String::from_utf8_lossy(&output.stdout));
        content.push_str("```\n\n");
    }

    // 3. Execution History
    content.push_str("## Error History\n");
    if let Some(error) = task.context.as_ref().and_then(|c| c.last_error.as_ref()) {
        content.push_str(&format!(
            "- **Last Error (Agent: {}):** {}\n",
            error.agent, error.message
        ));
    }

    // 4. Verification Check
    content.push_str("\n## Verification Check\n");
    content.push_str("- [ ] Logic consistent with Sxxxx?\n");
    content.push_str("- [ ] EARS Requirements satisfiable?\n");
    content.push_str("- [ ] Infrastructure blockers?\n");

    std::fs::write(&dashboard_path, content)?;
    Ok(dashboard_path)
}

async fn process_review_task(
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

    // 1. Delegate to Chief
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

    // 2. Post-Pulse Sync
    sync_status_from_workspace(paths.cwd, paths.workspace_path, paths.task_path)?;

    let updated_task = registry::read_task(paths.task_path)?;

    // 3. Quality Gate Check (RE-27)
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
    }

    Ok(())
}

fn sync_status_from_workspace(
    project_root: &Path,
    workspace_path: &Path,
    task_path: &Path,
) -> Result<()> {
    // Determine internal task path within the workspace
    // The workspace has a full copy of the forge/registry structure
    let rel_task_path = task_path.strip_prefix(project_root)?;
    let ws_task_path = workspace_path.join(rel_task_path);

    if ws_task_path.exists() {
        let ws_task = registry::read_task(&ws_task_path)?;
        registry::write_task(task_path, &ws_task)?;
    }

    Ok(())
}

async fn spawn_agent(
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

    // Capture output to a log file in the workspace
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

    // Basic Environment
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
    let silence_minutes = std::env::var("FORGE_SILENCE_TIMEOUT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let silence_seconds = std::env::var("FORGE_SILENCE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(silence_minutes * 60);
    let silence_duration = Duration::from_secs(silence_seconds); // Default 10 minutes heartbeat
    let pulse_start = Instant::now();
    let mut last_activity = Instant::now();

    // Log Tailing State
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
                    Ok(None) => stdout_reader = None, // EOF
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
                    Ok(None) => stderr_reader = None, // EOF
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
                // 1. Check for silence/hard timeouts
                let elapsed = pulse_start.elapsed();
                if elapsed >= timeout_duration {
                    let _ = child_guard.child.kill().await;
                    println!("[{}] [GOVERNOR] [{}] {} subagent HARD TIMEOUT after {} minutes", timestamp(), task_id, agent_tag, timeout_duration.as_secs() / 60);
                    return Err(anyhow!("{} subagent hard timed out after {} minutes", persona_name, timeout_duration.as_secs() / 60));
                }
                if last_activity.elapsed() >= silence_duration {
                    let _ = child_guard.child.kill().await;
                    println!("[{}] [GOVERNOR] [{}] {} subagent SILENCE TIMEOUT (No output for {} minutes)", timestamp(), task_id, agent_tag, silence_duration.as_secs() / 60);
                    return Err(anyhow!("{} subagent silence timeout (No output for {} minutes)", persona_name, silence_duration.as_secs() / 60));
                }

                // 2. Discover and Tail Workspace Logs (Agent logs, Sub-agent logs, etc.)
                if let Ok(entries) = std::fs::read_dir(workspace_path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            // EXCLUDE current log_path to avoid circular recursion
                            if path == log_path {
                                continue;
                            }

                            if name.starts_with("agent_") && (name.ends_with(".log") || name.ends_with("_err.log")) {
                                let offset = watched_logs.entry(path.clone()).or_insert_with(|| {
                                    std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                                });
                                if let Ok((mut file, meta)) = std::fs::File::open(&path).and_then(|f| f.metadata().map(|m| (f, m))) {
                                    let new_len = meta.len();
                                    if new_len > *offset
                                        && file.seek(SeekFrom::Start(*offset)).is_ok() {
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

fn process_log_line(line: &str, log_file: &mut std::fs::File, agent_tag: &str, task_id: &str) {
    use std::io::Write;
    let _ = writeln!(log_file, "{}", line);
    let _ = log_file.flush();

    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let lower = trimmed.to_lowercase();
    if lower.contains("yolo mode is enabled")
        || lower.contains("loaded cached credentials")
        || lower.contains("tool calls will be automatically approved")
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

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    pub fn setup_test_agents(path: &Path) {
        let agent_dir = path.join("forge/assets/agents");
        fs::create_dir_all(&agent_dir).unwrap();
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();

        let agent_md = "# AGENT: TEST\nContext: ${FORGE_TASK_ID}";
        fs::write(agent_dir.join("foreman.md"), agent_md).unwrap();
        fs::write(agent_dir.join("smith.md"), agent_md).unwrap();
        fs::write(agent_dir.join("inspector.md"), agent_md).unwrap();
        fs::write(agent_dir.join("auditor.md"), agent_md).unwrap();
        fs::write(agent_dir.join("chief.md"), agent_md).unwrap();
        fs::write(agent_dir.join("planner.md"), agent_md).unwrap();

        // Default mock gemini
        setup_mock_gemini(path, 0);
    }

    pub fn setup_mock_gemini(path: &Path, exit_code: i32) -> std::path::PathBuf {
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, format!("#!/bin/sh\nexit {}", exit_code)).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }
        gemini_path
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_processes_ready_task() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "test"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/B0001-T01.json"), &task).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
        assert!(result.is_ok());

        let updated_task = registry::read_task(&b_dir.join("tasks/B0001-T01.json")).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
        assert!(
            path.join("forge/.runtime/workspaces")
                .join(task_id)
                .exists()
        );

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_stuck_after_three_failures() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output()
            .unwrap();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        setup_mock_gemini(&path, 1);

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_on_logical_impossibility() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output()
            .unwrap();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let ws_task_path = workspace_path
            .join("forge/registry/blueprints/B0001/tasks")
            .join(format!("{}.json", task_id));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            // Mock gemini that reports logical impossibility
            let script = format!(
                "#!/bin/sh\nmkdir -p $(dirname '{}')\necho '{{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"T\",\"status\":\"COMPLETED\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"f\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"!\"}}]}}' > '{}'\nexit 0",
                ws_task_path.display(),
                task_id,
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }
        }

        let mut buffer: Vec<u8> = Vec::new();
        // Run with continuous: true and 2 pulses to see the escalation in the second pulse
        let _ = run_with_writer(path.clone(), &mut buffer, true, Some(2), false).await;

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Agent reported LOGICAL IMPOSSIBILITY"));
        assert!(
            output
                .contains("Logical impossibility detected. Spawning Planner for DEAD-LETTER task.")
        );
        assert_eq!(
            registry::read_task(&task_path).unwrap().status,
            TaskStatus::DeadLetter
        );

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_promotion_with_deprecated_dependency() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1/tasks");
        fs::create_dir_all(&b_dir).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };

        fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
        fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

        let mut buffer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        let t2_updated: Task =
            serde_json::from_str(&fs::read_to_string(b_dir.join("T2.json")).unwrap()).unwrap();
        assert_eq!(t2_updated.status, TaskStatus::Ready);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_baton_not_passed() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &task).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output()
            .unwrap();

        setup_mock_gemini(&path, 0);

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Pulse finished but baton was not passed"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_pulse_incomplete() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &task).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output()
            .unwrap();

        let workspace_path = path.join("forge/.runtime/workspaces").join("T1");
        let ws_task_path = workspace_path.join("forge/registry/blueprints/B1/tasks/T1.json");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            let script = format!(
                "#!/bin/sh\nmkdir -p $(dirname '{}')\necho '{{\"id\":\"T1\",\"blueprint\":\"B1\",\"title\":\"T\",\"status\":\"IN_PROGRESS\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[]}}' > '{}'\nexit 0",
                ws_task_path.display(),
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Pulse incomplete: Task remained IN_PROGRESS after execution"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_logical_impossibility_during_review() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        let task_id = "T1";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let ws_task_path = workspace_path.join("forge/registry/blueprints/B1/tasks/T1.json");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            let script = format!(
                "#!/bin/sh\nmkdir -p $(dirname '{}')\necho '{{\"id\":\"T1\",\"blueprint\":\"B1\",\"title\":\"T\",\"status\":\"REVIEW\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"chief\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"!\"}}]}}' > '{}'\nexit 0",
                ws_task_path.display(),
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Agent reported LOGICAL IMPOSSIBILITY during Review pulse"));

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_planner_on_dead_letter() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::DeadLetter,
            ..Default::default()
        };

        let mut writer = Vec::new();
        escalate_dead_letter(&path, &task, &mut writer)
            .await
            .expect("Escalation should succeed");

        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("Spawning Planner for DEAD-LETTER task"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[test]
    fn test_generate_crisis_dashboard() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let ws_path = path.join("ws");
        fs::create_dir_all(&ws_path).unwrap();

        let task = Task {
            id: "T1".to_string(),
            title: "Test Task".to_string(),
            ..Default::default()
        };

        let result = generate_crisis_dashboard(&path, &ws_path, &task);
        assert!(result.is_ok());
        let dashboard_path = result.unwrap();
        assert!(dashboard_path.exists());
        let content = fs::read_to_string(dashboard_path).unwrap();
        assert!(content.contains("CRISIS DASHBOARD"));
        assert!(content.contains("Test Task"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_autonomous_promotion() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();

        let mut buffer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        let t2_updated = registry::read_task(&b_dir.join("tasks/T2.json")).unwrap();
        assert_eq!(t2_updated.status, TaskStatus::Ready);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_worker_panic() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B1","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "T1";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        // Script that corrupts the task file and fails, causing handle_task_error to return Err
        let script = format!(
            "#!/bin/sh\necho 'corrupted' > '{}'\nexit 1",
            task_path.display()
        );
        fs::write(&gemini_path, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut buffer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;
        let output = String::from_utf8_lossy(&buffer);

        assert!(output.contains("Task processing failure"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_process_log_line_variants() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let log_path = temp.path().join("test.log");
        let mut file = fs::File::create(&log_path).unwrap();
        process_log_line("", &mut file, "tag", "T01");
        process_log_line("   ", &mut file, "tag", "T01");
        process_log_line("YOLO mode is enabled", &mut file, "tag", "T01");
        process_log_line("Loaded cached credentials", &mut file, "tag", "T01");
        process_log_line(
            "Tool calls will be automatically approved",
            &mut file,
            "tag",
            "T01",
        );
        process_log_line("jsonrpc: 2.0", &mut file, "tag", "T01");
        process_log_line("Executing tool: read_file", &mut file, "tag", "T01");
        process_log_line("● Working...", &mut file, "tag", "T01");
        process_log_line("pulse FINISHED", &mut file, "tag", "T01");
        process_log_line("pulse COMPLETED", &mut file, "tag", "T01");
        process_log_line("pulse FAILED", &mut file, "tag", "T01");
        process_log_line("ears_validate()", &mut file, "tag", "T01");
        process_log_line("Normal log line", &mut file, "tag", "T01");
        let content = fs::read_to_string(&log_path).unwrap();
        assert!(content.contains("Normal log line"));
        assert!(content.contains("jsonrpc"));
        assert!(content.contains("Executing tool"));
        assert!(content.contains("ears_validate()"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_spawn_agent_silence_timeout() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        let gemini_path = path.join("gemini");
        fs::write(&gemini_path, "#!/bin/sh\nsleep 100").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
        }
        let res = spawn_agent(&path, &path, "T1", "smith", None, None, false).await;
        unsafe {
            std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("silence timeout"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_spawn_agent_hard_timeout() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        let gemini_path = path.join("gemini");
        fs::write(
            &gemini_path,
            "#!/bin/sh\nwhile true; do echo \"working\"; sleep 1; done",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            std::env::set_var("FORGE_PULSE_TIMEOUT_SECONDS", "1");
        }
        let res = spawn_agent(&path, &path, "T1", "smith", None, None, false).await;
        unsafe {
            std::env::remove_var("FORGE_PULSE_TIMEOUT_SECONDS");
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("hard timed out"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_spawn_agent_log_tailing() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let gemini_path = path.join("gemini");
        // Script that creates another log file and waits a bit
        let script = "#!/bin/sh\necho 'sub-agent output' > agent_sub_1.log\nsleep 2\nexit 0";
        fs::write(&gemini_path, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let res = spawn_agent(&path, &path, "T1", "smith", None, None, false).await;
        assert!(res.is_ok());

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[test]
    fn test_handle_interactive_pulse() {
        let mut writer = Vec::new();
        let review = vec!["T1".to_string()];
        let ready = vec!["T2".to_string()];

        assert!(
            handle_interactive_pulse(
                &mut writer,
                true,
                &review,
                &ready,
                &mut std::io::empty(),
                true
            )
            .unwrap()
        );

        let mut input_yes = std::io::Cursor::new("y\n");
        assert!(
            handle_interactive_pulse(&mut writer, true, &review, &ready, &mut input_yes, false)
                .unwrap()
        );

        let mut input_no = std::io::Cursor::new("n\n");
        assert!(
            !handle_interactive_pulse(&mut writer, true, &review, &ready, &mut input_no, false)
                .unwrap()
        );

        // Test non-interactive
        assert!(
            handle_interactive_pulse(
                &mut writer,
                false,
                &review,
                &ready,
                &mut std::io::empty(),
                false
            )
            .unwrap()
        );
    }

    #[test]
    fn test_process_log_line_basic() {
        let temp = tempdir().unwrap();
        let log_path = temp.path().join("test.log");
        let mut log_file = std::fs::File::create(&log_path).unwrap();

        process_log_line("{\"jsonrpc\":\"2.0\"}", &mut log_file, "T", "T1");
        process_log_line("Executing tool", &mut log_file, "T", "T1");
        process_log_line("● Session", &mut log_file, "T", "T1");
        process_log_line("[2026] [AGENT] [T1] msg", &mut log_file, "T", "T1");
        process_log_line("  ears_validate()", &mut log_file, "T", "T1");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_planner_on_dead_letter_ready() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let task_id = "B0001-T01";
        let task = registry::Task {
            id: task_id.to_string(),
            status: registry::TaskStatus::DeadLetter,
            ..Default::default()
        };
        let task_path = path
            .join("forge/registry/blueprints/B0001/tasks")
            .join(format!("{}.json", task_id));
        fs::create_dir_all(task_path.parent().unwrap()).unwrap();
        fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

        let manifest = registry::Manifest {
            project: "Test".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![registry::SpecificationEntry {
                id: "S0001".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        fs::write(
            path.join("forge/registry/manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let mut writer = Vec::new();
        let result = run_with_writer(path.clone(), &mut writer, true, Some(1), false).await;
        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("Logical impossibility detected"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_handle_task_error_read_fail() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let task_path = path.join("missing.json");
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let paths = TaskPulsePaths {
            cwd: &path,
            task_id: "T1",
            task_path: &task_path,
            workspace_path: &path,
        };
        let res = handle_task_error(
            paths,
            anyhow::anyhow!("orig"),
            &tx,
            "agent",
            registry::TaskStatus::Ready,
        )
        .await;
        assert!(res.is_err());
        assert_eq!(res.unwrap_err().to_string(), "orig");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_stuck_escalation_full() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let task_id = "B0001-T01";
        let mut task = registry::Task {
            id: task_id.to_string(),
            status: registry::TaskStatus::Ready,
            ..Default::default()
        };
        task.context = Some(registry::PulseContext {
            failure_count: 2,
            last_error: Some(registry::ErrorContext {
                retry_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        });

        let task_dir = path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_path = task_dir.join(format!("{}.json", task_id));
        fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

        let manifest = registry::Manifest {
            project: "Test".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![registry::SpecificationEntry {
                id: "S0001".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        fs::write(
            path.join("forge/registry/manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let gemini_path = path.join("gemini");
        fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut writer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut writer, true, Some(1), false).await;
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, registry::TaskStatus::Stuck);
        let output = String::from_utf8_lossy(&writer);
        assert!(
            output.contains("Moving to STUCK") && output.contains("Crisis Dashboard generated")
        );

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_run_with_writer_manifest_not_found() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let mut buffer = Vec::new();
        let res = run_with_writer(path, &mut buffer, false, Some(1), false).await;
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("Manifest not found"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_run_with_writer_idle() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();
        let mut buffer = Vec::new();
        let res = run_with_writer(path, &mut buffer, false, Some(1), false).await;
        assert!(res.is_ok());
        assert!(String::from_utf8_lossy(&buffer).contains("Facility IDLE"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_inspector_escalation() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B1","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            context: Some(registry::PulseContext {
                failure_count: 1, // Trigger Inspector
                ..Default::default()
            }),
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &task).unwrap();

        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output()
            .unwrap();

        let mut buffer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), false).await;

        // Check if Inspector log was created
        let ws_path = path.join("forge/.runtime/workspaces/T1");
        let mut inspector_log_found = false;
        if let Ok(entries) = std::fs::read_dir(ws_path) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .contains("agent_inspector")
                {
                    inspector_log_found = true;
                    break;
                }
            }
        }
        assert!(
            inspector_log_found,
            "Inspector log should have been created"
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_handle_interactive_pulse_cancelled() {
        let mut writer = Vec::new();
        let mut reader = std::io::Cursor::new("n\n");
        let res = handle_interactive_pulse(
            &mut writer,
            true,
            &["T1".to_string()],
            &[],
            &mut reader,
            false,
        )
        .unwrap();
        assert!(!res);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_spawn_agent_stderr_output() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        let gemini_path = path.join("gemini");
        fs::write(
            &gemini_path,
            "#!/bin/sh\necho \"error message\" >&2\nexit 0",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }
        let res = spawn_agent(&path, &path, "T1", "smith", None, None, false).await;
        assert!(res.is_ok());
        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[test]
    fn test_sync_status_from_workspace_not_found() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let project_root = path.join("project");
        let workspace_path = path.join("ws");
        let task_path = project_root.join("forge/registry/blueprints/B1/tasks/T1.json");
        fs::create_dir_all(task_path.parent().unwrap()).unwrap();
        fs::create_dir_all(&workspace_path).unwrap();

        let res = sync_status_from_workspace(&project_root, &workspace_path, &task_path);
        assert!(res.is_ok()); // Should just return Ok if ws task doesn't exist
    }
}
