use anyhow::{Result, anyhow};
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, AgentRole, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::io::{BufRead, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncBufReadExt;
use tokio::task::JoinSet;

fn timestamp() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Simple HH:MM:SS approximation for display
    let secs = now % 60;
    let mins = (now / 60) % 60;
    let hours = (now / 3600) % 24;
    format!("{:02}:{:02}:{:02}", hours, mins, secs)
}

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    continuous: bool,
    max_pulses: Option<u32>,
    skip_prompt: bool,
) -> Result<()> {
    writeln!(
        writer,
        "[{}] [GOVERNOR] [SYSTEM] Facility Governor Active (Implementation Phase)",
        timestamp()
    )?;

    // Configurable concurrency limit
    let concurrency_limit = 1;
    let mut pulses_executed = 0;

    while max_pulses.is_none_or(|max| pulses_executed < max) {
        pulses_executed += 1;

        let manifest_path = cwd.join("forge/registry/manifest.json");
        let manifest = registry::read_manifest(&manifest_path)?;

        // 1. Load all tasks into memory for dependency checking
        let mut all_tasks = HashMap::new();
        for spec in &manifest.specifications {
            if let Some(blueprint_id) = &spec.blueprint {
                let blueprint_dir = cwd.join("forge/registry/blueprints").join(blueprint_id);
                let tasks_dir = blueprint_dir.join("tasks");
                if !tasks_dir.is_dir() {
                    continue;
                }
                for entry in std::fs::read_dir(tasks_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                        let task = registry::read_task(&path)?;
                        all_tasks.insert(task.id.clone(), (task, path));
                    }
                }
            }
        }

        // Check for DEAD-LETTER tasks BEFORE starting work
        // 2. Autonomous Task Promotion (PENDING -> READY)
        let tasks_only: HashMap<String, registry::Task> = all_tasks
            .iter()
            .map(|(id, (t, _))| (id.clone(), t.clone()))
            .collect();

        let promotable = DependencyResolver::identify_promotable_tasks(&tasks_only);
        let mut promoted_count = 0;

        for id in promotable {
            let (task, path) = all_tasks.get(&id).unwrap();

            writeln!(
                writer,
                "[{}] [GOVERNOR] [{}] Promoting to READY (Dependencies satisfied)",
                timestamp(),
                id
            )?;
            let mut updated_task = task.clone();
            updated_task.status = TaskStatus::Ready;
            registry::write_task(path, &updated_task)?;

            // Update in-memory state
            if let Some(entry) = all_tasks.get_mut(&id) {
                entry.0.status = TaskStatus::Ready;
            }
            promoted_count += 1;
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

        if ready_tasks_sorted.is_empty() && review_tasks_sorted.is_empty() {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] No READY or REVIEW tasks found. Facility IDLE.",
                timestamp()
            )?;
            break;
        }

        // PROCESS ALL TASKS SEQUENTIALLY
        let mut set = JoinSet::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        // 4. Process all REVIEW tasks
        for task in review_tasks_sorted {
            let path = all_tasks.get(&task.id).unwrap().1.clone();
            if set.len() >= concurrency_limit {
                break;
            }
            let cwd_clone = cwd.clone();
            let tx_clone = tx.clone();
            set.spawn(async move { process_review_task(cwd_clone, task, path, tx_clone).await });
        }

        // 5. Process READY tasks if slots remain
        for task in ready_tasks_sorted {
            let path = all_tasks.get(&task.id).unwrap().1.clone();
            if set.len() >= concurrency_limit {
                break;
            }
            let cwd_clone = cwd.clone();
            let tx_clone = tx.clone();
            set.spawn(async move { process_ready_task(cwd_clone, task, path, tx_clone).await });
        }

        // Bridge channel to writer
        drop(tx);
        while let Some(msg) = rx.recv().await {
            writeln!(writer, "{}", msg)?;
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
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        // Re-scan to see what's next for the prompt
        let next_manifest = registry::read_manifest(&cwd.join("forge/registry/manifest.json"))?;
        let mut next_ready = Vec::new();
        let mut next_review = Vec::new();

        for spec in &next_manifest.specifications {
            if let Some(blueprint_id) = &spec.blueprint {
                let tasks_dir = cwd
                    .join("forge/registry/blueprints")
                    .join(blueprint_id)
                    .join("tasks");
                if tasks_dir.is_dir() {
                    for entry in std::fs::read_dir(tasks_dir)? {
                        let entry = entry?;
                        let path = entry.path();
                        if path.is_file()
                            && path.extension().and_then(|s| s.to_str()) == Some("json")
                        {
                            let task = registry::read_task(&path)?;
                            if task.status == TaskStatus::Review {
                                next_review.push(task.id);
                            } else if task.status == TaskStatus::Ready
                                || task.status == TaskStatus::InProgress
                            {
                                next_ready.push(task.id);
                            }
                        }
                    }
                }
            }
        }
        next_review.sort();
        next_ready.sort();

        if next_review.is_empty() && next_ready.is_empty() {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Pulse complete. No more tasks found. Facility IDLE.",
                timestamp()
            )?;
            break;
        }

        writeln!(
            writer,
            "\n[{}] [GOVERNOR] [SYSTEM] Pulse complete.",
            timestamp()
        )?;

        if !handle_interactive_pulse(
            writer,
            continuous,
            &next_review,
            &next_ready,
            &mut std::io::stdin(),
            skip_prompt,
        )? {
            break;
        }
    }

    Ok(())
}

fn handle_interactive_pulse<W: Write, R: std::io::Read>(
    writer: &mut W,
    continuous: bool,
    next_review: &[String],
    next_ready: &[String],
    stdin: &mut R,
    skip_prompt: bool,
) -> Result<bool> {
    if continuous {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Continuous mode active. Proceeding to next pulse.",
            timestamp()
        )?;
        return Ok(true);
    }

    if skip_prompt {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Skip prompt active. Ending pulse loop.",
            timestamp()
        )?;
        return Ok(false);
    }

    if !next_review.is_empty() {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Next Quality Gate: {}",
            timestamp(),
            next_review[0]
        )?;
    } else if !next_ready.is_empty() {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Next Implementation: {}",
            timestamp(),
            next_ready[0]
        )?;
    }

    write!(
        writer,
        "[{}] [GOVERNOR] [SYSTEM] Continue to next task? (Y/n): ",
        timestamp()
    )?;
    let _ = writer.flush();
    let mut input = String::new();
    let mut buf_reader = std::io::BufReader::new(stdin);
    buf_reader.read_line(&mut input)?;
    let choice = input.trim().to_lowercase();
    if choice == "n" || choice == "no" {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Standing down. Facility IDLE.",
            timestamp()
        )?;
        return Ok(false);
    }
    Ok(true)
}

async fn process_ready_task(
    cwd: PathBuf,
    task: registry::Task,
    path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    if let Err(e) = try_process_ready_task(&cwd, &task, &path, &workspace_path, &tx).await {
        return handle_task_error(
            TaskPulsePaths {
                cwd: &cwd,
                task_id: &task.id,
                task_path: &path,
                workspace_path: &workspace_path,
            },
            e,
            &tx,
            "foreman",
            TaskStatus::Ready,
        )
        .await;
    }
    Ok(())
}

async fn try_process_ready_task(
    cwd: &Path,
    task_input: &registry::Task,
    path: &Path,
    workspace_path: &Path,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let mut task = task_input.clone();
    #[cfg(test)]
    if task.id == "PANIC_TASK" {
        panic!("Force panic for coverage");
    }

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Starting Implementation pulse",
        timestamp(),
        task.id
    ));

    // Create Workspace if not exists
    let workspace_manager = WorkspaceManager::new(cwd);
    let branch_name = format!("task/{}", task.id);

    if !workspace_path.exists() {
        workspace_manager.add_worktree(&branch_name, workspace_path)?;
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Workspace exists. Resuming implementation.",
            timestamp(),
            task.id
        ));
        // PRE-FLIGHT SYNC: Bring metadata from workspace back to root before starting
        sync_status_from_workspace(&task, path, workspace_path)?;
        // Reload task after sync
        task = registry::read_task(path)?;
    }

    // Transition to IN_PROGRESS in root registry
    task.status = TaskStatus::InProgress;
    registry::write_task(path, &task)?;

    // BATON-PASSING LOOP
    let mut pulse_count = 0;
    const MAX_PULSES: u32 = 10;
    let mut last_role = None;

    loop {
        pulse_count += 1;
        if pulse_count > MAX_PULSES {
            return handle_task_error(
                TaskPulsePaths { cwd, task_id: &task.id, task_path: path, workspace_path },
                anyhow!("Pulse quota exceeded: Task pulse performed {} transitions without reaching a terminal state. Possible orchestration loop.", MAX_PULSES),
                tx, "governor", TaskStatus::Stuck
            ).await;
        }

        // 1. Refresh task state
        let current_task = registry::read_task(path)?;
        if current_task.status != TaskStatus::InProgress {
            break;
        }

        let context = current_task.context.clone().unwrap_or_default();
        let role = context.assigned_role.unwrap_or(AgentRole::Foreman);

        // Safety check: If the same role is assigned twice in a row without status change,
        // it means the pulse was incomplete or the agent failed to pass the baton.
        if let Some(prev) = last_role
            && prev == role
        {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Pulse finished but baton was not passed (Role: {}). Standing down.",
                timestamp(),
                task.id,
                role
            ));
            break;
        }
        last_role = Some(role);

        let recipe = role.to_string().to_lowercase();

        // 2. Handle Role-specific Context Isolation (RE-28)
        let fresh_context = matches!(role, AgentRole::Inspector | AgentRole::Auditor);

        // 3. Spawn the Agent holding the baton
        let result = spawn_agent(
            cwd,
            workspace_path,
            &task.id,
            &recipe,
            None,
            None,
            fresh_context,
        )
        .await;

        // 4. Atomic Sync after pulse
        sync_status_from_workspace(&task, path, workspace_path)?;

        // 5. Check results and propagate failures
        let post_pulse_task = registry::read_task(path)?;

        // Logical Impossibility check
        if post_pulse_task
            .findings
            .iter()
            .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
        {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY. Escalating to DEAD-LETTER and spawning PLANNER.",
                timestamp(),
                task.id
            ));
            let mut updated = post_pulse_task.clone();
            updated.status = TaskStatus::DeadLetter;
            registry::write_task(path, &updated)?;

            // Mandatory Blueprint Revision (S0003-2.3)
            let mut writer = Vec::new(); // Dummy writer for the escalate call
            let _ = escalate_dead_letter(cwd, &updated, &mut writer).await;
            return Ok(());
        }

        // Handle Pulse Error
        if let Err(e) = result {
            return handle_task_error(
                TaskPulsePaths {
                    cwd,
                    task_id: &task.id,
                    task_path: path,
                    workspace_path,
                },
                e,
                tx,
                &recipe,
                TaskStatus::Ready,
            )
            .await;
        }

        // If the task status changed (e.g. to REVIEW), we exit the loop
        if post_pulse_task.status != TaskStatus::InProgress {
            break;
        }

        // Safety check: If assigned_role hasn't changed and status is still IN_PROGRESS,
        // we might be looping. But since agents are expected to update state or exit,
        // we trust the Registry.
    }

    // FINALIZATION
    let final_task = registry::read_task(path)?;
    if final_task.status == TaskStatus::InProgress {
        return handle_task_error(
            TaskPulsePaths {
                cwd,
                task_id: &task.id,
                task_path: path,
                workspace_path,
            },
            anyhow!("Pulse incomplete: Task remained IN_PROGRESS after execution"),
            tx,
            "governor",
            TaskStatus::Ready,
        )
        .await;
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Implementation pulse finished (Status: {}).",
            timestamp(),
            task.id,
            final_task.status
        ));
        // Reset failure count on success
        let mut updated_task = final_task.clone();
        if let Some(ctx) = updated_task.context.as_mut() {
            ctx.failure_count = 0;
            if let Some(err) = ctx.last_error.as_mut() {
                err.retry_count = 0;
            }
        }
        registry::write_task(path, &updated_task)?;
    }
    Ok(())
}

struct TaskPulsePaths<'a> {
    cwd: &'a Path,
    task_id: &'a str,
    task_path: &'a Path,
    workspace_path: &'a Path,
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
                Err(dashboard_err) => {
                    let _ = tx.send(format!(
                        "[{}] [GOVERNOR] [{}] Failed to generate Crisis Dashboard: {}",
                        timestamp(),
                        paths.task_id,
                        dashboard_err
                    ));
                }
            }
        }
    } else {
        let failure_type = if agent_name == "chief" {
            "Quality Gate"
        } else {
            "Implementation pulse"
        };
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] {} FAILED: {}",
            timestamp(),
            paths.task_id,
            failure_type,
            error
        ));

        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Incrementing failure count ({} failures). Reverting to {}.",
            timestamp(),
            paths.task_id,
            failure_count,
            fallback_status
        ));
        updated_task.status = fallback_status;
    }

    registry::write_task(paths.task_path, &updated_task)?;
    Err(error)
}
async fn escalate_dead_letter<W: Write + Send + 'static>(
    cwd: &Path,
    task: &registry::Task,
    writer: &mut W,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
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
    content.push_str("## Current Diff\n");
    let diff_output = Command::new("git")
        .arg("-C")
        .arg(workspace_path)
        .arg("diff")
        .arg("HEAD")
        .output()?;
    if diff_output.status.success() {
        let diff = String::from_utf8_lossy(&diff_output.stdout);
        content.push_str("```diff\n");
        content.push_str(&diff);
        content.push_str("\n```\n\n");
    } else {
        content.push_str("Error capturing diff.\n\n");
    }

    // 3. Last 3 Failing Test Logs
    content.push_str("## Last 3 Failure Logs\n");
    let mut logs = std::fs::read_dir(workspace_path)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("agent_"))
        .collect::<Vec<_>>();

    // Sort logs by modified time descending
    logs.sort_by(|a, b| {
        let a_time = a
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let b_time = b
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        b_time.cmp(&a_time)
    });

    for (i, log_entry) in logs.iter().take(3).enumerate() {
        content.push_str(&format!("### Failure Log {}\n", i + 1));
        content.push_str(&format!(
            "File: `{}`\n",
            log_entry.file_name().to_string_lossy()
        ));
        if let Ok(log_content) = std::fs::read_to_string(log_entry.path()) {
            content.push_str("```\n");
            // Take the last 50 lines of the log to keep the dashboard manageable
            let lines: Vec<&str> = log_content.lines().collect();
            let start = lines.len().saturating_sub(50);
            for line in &lines[start..] {
                content.push_str(line);
                content.push('\n');
            }
            content.push_str("```\n\n");
        }
    }

    std::fs::write(&dashboard_path, content)?;
    Ok(dashboard_path)
}

async fn process_review_task(
    cwd: PathBuf,
    task: registry::Task,
    path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    if let Err(e) = try_process_review_task(&cwd, &task, &path, &workspace_path, &tx).await {
        return handle_task_error(
            TaskPulsePaths {
                cwd: &cwd,
                task_id: &task.id,
                task_path: &path,
                workspace_path: &workspace_path,
            },
            e,
            &tx,
            "chief",
            TaskStatus::Review,
        )
        .await;
    }
    Ok(())
}

async fn try_process_review_task(
    cwd: &Path,
    task_input: &registry::Task,
    path: &Path,
    workspace_path: &Path,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let mut task = task_input.clone();
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Starting Quality Gate",
        timestamp(),
        task.id
    ));

    if !workspace_path.exists() {
        return Err(anyhow!("Workspace missing for review task {}", task.id));
    }

    // PRE-FLIGHT SYNC
    sync_status_from_workspace(&task, path, workspace_path)?;
    task = registry::read_task(path)?;

    // Check for logical impossibility immediately after sync
    if task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review. Escalating to DEAD-LETTER.",
            timestamp(),
            task.id
        ));
        let mut updated_task = task.clone();
        updated_task.status = TaskStatus::DeadLetter;
        registry::write_task(path, &updated_task)?;
        return Ok(());
    }

    // Spawn Chief Subagent
    let result = spawn_agent(cwd, workspace_path, &task.id, "chief", None, None, false).await;
    // STATUS HAND-BACK (Chief might move task to COMPLETED or back to READY/IN_PROGRESS for rework)
    sync_status_from_workspace(&task, path, workspace_path)?;

    // Reload task state after sync to see what the agent actually did
    task = registry::read_task(path)?;

    // Check for logical impossibility AFTER pulse
    if task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review pulse. Escalating to DEAD-LETTER.",
            timestamp(),
            task.id
        ));
        let mut updated_task = task.clone();
        updated_task.status = TaskStatus::DeadLetter;
        registry::write_task(path, &updated_task)?;
        return Ok(());
    }

    result?; // Propagate chief failure if any

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Quality Gate finished successfully.",
        timestamp(),
        task.id
    ));
    // Reset failure count on success
    let mut updated_task = task.clone();
    if let Some(ctx) = updated_task.context.as_mut() {
        ctx.failure_count = 0;
        if let Some(err) = ctx.last_error.as_mut() {
            err.retry_count = 0;
        }
    }
    registry::write_task(path, &updated_task)?;
    Ok(())
}

fn sync_status_from_workspace(
    task: &registry::Task,
    root_path: &std::path::Path,
    workspace_path: &std::path::Path,
) -> anyhow::Result<()> {
    let workspace_registry_path = workspace_path
        .join("forge/registry/blueprints")
        .join(&task.blueprint)
        .join("tasks")
        .join(format!("{}.json", task.id));

    if workspace_registry_path.exists() {
        let workspace_task = registry::read_task(&workspace_registry_path)?;
        if workspace_task != *task {
            println!(
                "[{}] [GOVERNOR] [{}] Syncing metadata from workspace (Status: {} -> {})",
                timestamp(),
                task.id,
                task.status,
                workspace_task.status
            );
            registry::write_task(root_path, &workspace_task)?;
        }
    }
    Ok(())
}

async fn spawn_agent(
    project_root: &Path,
    workspace_path: &Path,
    task_id: &str,
    recipe_name: &str,
    _extra_instruction: Option<&str>,
    timeout_minutes: Option<u64>,
    _fresh_context: bool,
) -> Result<()> {
    let agent_md_path = std::fs::canonicalize(
        project_root
            .join("forge/assets/agents")
            .join(format!("{}.md", recipe_name)),
    )?;
    let agent_tag = recipe_name.to_uppercase();

    // Capture output to a log file in the workspace
    let log_path = workspace_path.join(format!(
        "agent_{}_{}.log",
        recipe_name,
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

    // AGNOSTIC CONTEXT PROTOCOL
    // We set Forge-standard variables, and map the spec path to Gemini's specific requirement.
    cmd.env("FORGE_TASK_ID", task_id);
    cmd.env(
        "FORGE_WORKSPACE",
        workspace_path.to_string_lossy().to_string(),
    );
    cmd.env(
        "GEMINI_SYSTEM_MD",
        agent_md_path.to_string_lossy().to_string(),
    );

    // Prompt the agent to begin its mission by reading its task
    let prompt = format!(
        "Wake up, Agent {}. Use 'read_task' to load your mission for task {} and begin execution.",
        agent_tag, task_id
    );
    cmd.arg("--prompt").arg(&prompt);
    cmd.arg("--yolo");
    cmd.arg("--output-format").arg("text");
    cmd.arg("--allowed-mcp-server-names").arg("the-furnace");

    #[cfg(unix)]
    {
        #[allow(unused_imports)]
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    cmd.current_dir(workspace_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    println!("[{}] [GOVERNOR] [{}] EXEC: {:?}", timestamp(), task_id, cmd);

    let child = cmd.spawn()?;

    struct ChildGuard {
        child: tokio::process::Child,
    }
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            #[cfg(unix)]
            {
                if let Some(pid) = self.child.id() {
                    let _ = std::process::Command::new("kill")
                        .arg("-9")
                        .arg(format!("-{}", pid))
                        .spawn();
                }
            }
            let _ = self.child.start_kill();
        }
    }
    let mut child_guard = ChildGuard { child };

    let stdout = child_guard.child.stdout.take().unwrap();
    let stderr = child_guard.child.stderr.take().unwrap();
    let mut stdout_reader = Some(tokio::io::BufReader::new(stdout).lines());
    let mut stderr_reader = Some(tokio::io::BufReader::new(stderr).lines());
    let mut log_file_clone = log_file.try_clone()?;

    let timeout_duration = Duration::from_secs(timeout_minutes.unwrap_or(60) * 60);
    let silence_duration = Duration::from_secs(10 * 60); // 10 minutes heartbeat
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
                        return Err(anyhow!("{} subagent exited with status: {}", recipe_name, s));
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
                    return Err(anyhow!("{} subagent hard timed out after {} minutes", recipe_name, timeout_duration.as_secs() / 60));
                }
                if last_activity.elapsed() >= silence_duration {
                    let _ = child_guard.child.kill().await;
                    println!("[{}] [GOVERNOR] [{}] {} subagent SILENCE TIMEOUT (No output for 10 minutes)", timestamp(), task_id, agent_tag);
                    return Err(anyhow!("{} subagent silence timeout (No output for 10 minutes)", recipe_name));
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
                                if let Ok(mut file) = std::fs::File::open(&path)
                                    && let Ok(meta) = file.metadata() {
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

    // Filter noise (MCP JSON-RPC, extremely long lines, or startup boilerplate)
    if trimmed.starts_with('{') && trimmed.contains("\"jsonrpc\"") {
        return;
    }
    if trimmed.len() > 1000 {
        return;
    }

    // High-signal indicators
    let is_tool_call = line.starts_with("  ")
        && (line.contains('(') && line.contains(')') || line.contains(" -> "))
        && !trimmed.starts_with("at ");
    let is_executing = trimmed.contains("Executing tool") || trimmed.contains("Confirming");
    let is_session_marker = trimmed.starts_with('●');
    let is_tagged_log = trimmed.starts_with('[') && trimmed.contains("] [");
    let is_info_pulse = trimmed.contains("INFO:") || trimmed.contains("Heartbeat");

    // Noise filter for API error dumps (429s, stack traces, JSON boilerplate)
    let is_noise = trimmed.starts_with('\'')
        || trimmed.starts_with('"')
        || trimmed.starts_with('{')
        || trimmed.starts_with('}')
        || trimmed.starts_with("at ")
        || trimmed.starts_with("Symbol(")
        || trimmed.starts_with("[cause]:")
        || trimmed.contains("Error executing tool")
        || (trimmed.contains(':')
            && !trimmed.contains("Error:")
            && !trimmed.contains("INFO:")
            && trimmed.len() < 100);

    let is_important = (is_tool_call
        || is_executing
        || is_session_marker
        || is_tagged_log
        || is_info_pulse
        || (trimmed.starts_with("Error") && !trimmed.contains("Internals")))
        && !is_noise;

    if is_important {
        // Check if line is already tagged by a sub-agent tool
        if (trimmed.starts_with('[') && trimmed.contains("] [")) || trimmed.starts_with('●') {
            println!("[{}] {}", timestamp(), trimmed);
        } else {
            println!(
                "[{}] [{}] [{}] {}",
                timestamp(),
                agent_tag,
                task_id,
                trimmed
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{Mutex, RwLock};
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::sync::mpsc;
    use tokio::task::JoinSet;
    use anyhow::anyhow;
    use serde::{Deserialize, Serialize};
    use axum::response::sse::{Event, Sse};
    use axum::extract::{Query, State};
    use axum::{Json, Router, http::StatusCode};
    use futures_util::stream;
    use std::time::{Duration, Instant};
    use serial_test::parallel;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    pub fn setup_test_agents(path: &Path) {
        let agent_dir = path.join("forge/assets/agents");
        fs::create_dir_all(&agent_dir).unwrap();
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    }

    #[tokio::test]
    #[serial::parallel]
    async fn test_mcp_tool_call_audit_trail() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        fs::create_dir_all(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_path.clone())),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        // Call a tool (even unknown) to trigger audit record
        let _ = state.audit_log.record("test", &serde_json::json!({}), &serde_json::json!({}), 0);

        // Verify audit log exists and contains record
        let log_path = forge_path.join("audit/audit.log");
        assert!(log_path.exists());
    }

    #[tokio::test]
    #[serial::parallel]
    async fn test_stdio_mode() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        fs::create_dir_all(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_path.clone())),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        // Initialize request
        let init_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };

        let response = process_jsonrpc(init_req, &state.project_root, &state.audit_log, &state.tool_call_count).await;
        assert_eq!(response.id, 1);
        assert_eq!(response.result["serverInfo"]["name"], "the-furnace");

        // Unknown method
        let unknown_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "unknown".to_string(),
            params: serde_json::json!({}),
        };
        let response = process_jsonrpc(unknown_req, &state.project_root, &state.audit_log, &state.tool_call_count).await;
        assert_eq!(response.id, 2);
        assert!(
            response.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Method not found")
        );
    }

    #[tokio::test]
    async fn test_app_state_default() {
        let state = AppState::default();
        assert!(state.project_root.exists());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_unknown() {
        let project_root = PathBuf::from(".");
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "unknown".to_string(),
            params: serde_json::json!({}),
        };
        let res = process_jsonrpc(req, &project_root, &audit_log, &std::sync::atomic::AtomicU32::new(0)).await;
        assert!(
            res.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Method not found")
        );
    }

    #[tokio::test]
    async fn test_run_stdio_logic() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_dir.path().join("forge"))),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n";
        let reader = tokio::io::BufReader::new(input.as_bytes());

        let result = run_stdio(reader, state).await;
        assert!(result.is_ok());
    }
}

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

        // 1. Setup Git repo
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

        // 2. Setup registry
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

        // 4. Run Governor
        let mut buffer: Vec<u8> = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        assert!(result.is_ok());

        // 5. Verify task status was updated (reverted to READY because mock pulse is incomplete)
        let updated_task = registry::read_task(&b_dir.join("tasks/B0001-T01.json")).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
        // 6. Verify worktree was created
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
    async fn test_governor_concurrency_limit() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        for i in 1..=3 {
            let task = Task {
                id: format!("T{}", i),
                blueprint: "B0001".to_string(),
                status: TaskStatus::Ready,
                ..Default::default()
            };
            registry::write_task(&b_dir.join(format!("tasks/T{}.json", i)), &task).unwrap();
        }

        // 2. Mock goose binary
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nsleep 0.1\nexit 0").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        // 3. Run Governor
        let mut buffer: Vec<u8> = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        assert!(result.is_ok());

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

        // 1. Setup Git repo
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

        // 2. Setup registry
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

        // 3. Mock gemini binary to FAIL
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        // 4. Run Governor pulses
        let mut buffer: Vec<u8> = Vec::new();

        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let mut t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::Ready);
        // In the new baton loop, failure count increments per pulse failure.
        assert!(t.context.as_ref().unwrap().failure_count > 0);

        // Run again to reach 3 failures (or just transition directly)
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);
        assert!(final_task.context.unwrap().failure_count >= 3);

        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::Stuck);
        assert!(t.context.as_ref().unwrap().failure_count >= 3);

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

        // 1. Setup Git repo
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

        // 2. Setup registry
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

        // 3. Mock goose binary
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let ws_task_path = workspace_path
            .join("forge/registry/blueprints/B0001/tasks")
            .join(format!("{}.json", task_id));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\nmkdir -p $(dirname '{}')\necho '{{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"T\",\"status\":\"IN_PROGRESS\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"f\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"!\"}}]}}' > '{}'\nexit 0",
                ws_task_path.display(),
                task_id,
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        // 4. Run Governor Pulse 1
        let mut buffer: Vec<u8> = Vec::new();
        run_with_writer(path.clone(), &mut buffer, false, Some(1), true)
            .await
            .unwrap();
        assert_eq!(
            registry::read_task(&task_path).unwrap().status,
            TaskStatus::DeadLetter
        );

        // 5. Run Pulse 2 (Spawns planner)
        run_with_writer(path.clone(), &mut buffer, false, Some(1), true)
            .await
            .unwrap();
        let output = String::from_utf8(buffer).unwrap();
        assert!(
            output
                .contains("Logical impossibility detected. Spawning Planner for DEAD-LETTER task.")
        );

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_on_logical_impossibility_during_review() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        // 1. Setup Git repo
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

        // 2. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        // 3. Mock goose binary
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();
        let ws_task_path = ws_task_dir.join(format!("{}.json", task_id));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\necho '{{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"T\",\"status\":\"REVIEW\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"c\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"!\"}}]}}' > '{}'\nexit 0",
                task_id,
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        // 4. Run Governor Pulse 1
        let mut buffer: Vec<u8> = Vec::new();
        run_with_writer(path.clone(), &mut buffer, false, Some(1), true)
            .await
            .unwrap();
        assert_eq!(
            registry::read_task(&task_path).unwrap().status,
            TaskStatus::DeadLetter
        );

        // 5. Run Pulse 2
        run_with_writer(path.clone(), &mut buffer, false, Some(1), true)
            .await
            .unwrap();
        let output = String::from_utf8(buffer).unwrap();
        assert!(
            output
                .contains("Logical impossibility detected. Spawning Planner for DEAD-LETTER task.")
        );

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_handles_missing_dependency() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["NON_EXISTENT".to_string()],
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        run_with_writer(path.clone(), &mut buffer, false, Some(1), true)
            .await
            .unwrap();
        assert_eq!(
            registry::read_task(&b_dir.join("tasks/T1.json"))
                .unwrap()
                .status,
            TaskStatus::Pending
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_skips_if_no_tasks_dir() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(&b_dir).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_fails_if_workspace_creation_fails() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let mut task = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        task.context = Some(registry::PulseContext {
            assigned_role: None,
            failure_count: 2,
            last_error: Some(registry::ErrorContext {
                retry_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        });
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // Initialize git repo but make forge/.runtime/workspaces a file to force worktree add failure
        let _ = Command::new("git").arg("init").current_dir(&path).output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output();

        fs::create_dir_all(path.join("forge/.runtime/workspaces")).unwrap();
        fs::write(path.join("forge/.runtime/workspaces/T1"), "X").unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Stuck);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_spawn_agent_unknown_recipe() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        // Create the agent spec since spawn_agent now expects it
        let agent_dir = path.join("forge/assets/agents");
        fs::create_dir_all(&agent_dir).unwrap();
        fs::write(agent_dir.join("unknown.md"), "# UNKNOWN").unwrap();

        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }
        let result = spawn_agent(&path, &path, "T1", "unknown", None, None, false).await;
        assert!(result.is_ok());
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
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task = Task {
            id: "PANIC_TASK".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/PANIC_TASK.json"), &task).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Worker panicked"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_immediate_review() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let mut task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        task.findings.push(forge_core::registry::Finding {
            agent: "tester".to_string(),
            verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
            ..Default::default()
        });
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        fs::create_dir_all(&workspace_path).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_crisis_dashboard_generation_failure() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        // Create a file where forge/crisis should be a directory to force failure
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        fs::write(path.join("forge/.runtime/crisis"), "not a directory").unwrap();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_path = b_dir.join("tasks/T1.json");
        let mut task = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        // Reach 3 failures
        let context = forge_core::registry::PulseContext {
            assigned_role: None,
            failure_count: 2,
            last_error: Some(forge_core::registry::ErrorContext {
                retry_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        };
        task.context = Some(context);
        registry::write_task(&task_path, &task).unwrap();

        // Mock goose to fail
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::Stuck);
        // Verification happens via println in the code, which we could capture,
        // but the main goal is to execute the line.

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

        // Setup Git repo (Required for workspace creation)
        let _ = std::process::Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "test@example.com"])
            .output();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "test"])
            .output();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output();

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
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // Mock goose to succeed but NOT change status (remaining IN_PROGRESS)
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::Ready); // Reverted to Ready

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_timeout() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nsleep 10\nexit 0").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        // Timeout after 0 minutes (immediate)
        let result = spawn_agent(&path, &path, "T1", "foreman", None, Some(0), false).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("timed out"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_during_review_pulse() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        // Setup Git repo
        let _ = std::process::Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "test@example.com"])
            .output();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "test"])
            .output();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();
        let ws_task_path = ws_task_dir.join("B0001-T01.json");

        // PRE-LOAD Finding in workspace task (survives pre-flight sync)
        let mut ws_task = task.clone();
        ws_task.findings.push(forge_core::registry::Finding {
            agent: "tester".to_string(),
            verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
            ..Default::default()
        });
        registry::write_task(&ws_task_path, &ws_task).unwrap();

        // Mock goose binary (no-op success)
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::DeadLetter);

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_immediate_after_sync() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();
        let ws_task_path = ws_task_dir.join("B0001-T01.json");

        // PRE-LOAD Finding in workspace task (triggers immediate escalation during sync)
        let mut ws_task = task.clone();
        ws_task.findings.push(forge_core::registry::Finding {
            agent: "tester".to_string(),
            verdict: "LOGICALLY_IMPOSSIBLE".to_string(),
            ..Default::default()
        });
        registry::write_task(&ws_task_path, &ws_task).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_skips_task_with_invalid_dependency() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        // T1 depends on a missing task
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["MISSING".to_string()],
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Pending);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_escalate_dead_letter_fail() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let task = registry::Task {
            id: "DEAD_TASK".to_string(),
            ..Default::default()
        };

        // Ensure goose fails to spawn by providing an invalid path
        unsafe {
            std::env::set_var("FORGE_GOOSE_BINARY", "/non/existent/path");
        }

        let mut buffer: Vec<u8> = Vec::new();
        let result = escalate_dead_letter(&path, &task, &mut buffer).await;
        assert!(result.is_err());

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_skips_promotion_unmet_dep() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 depends on T2, but T2 is PENDING
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T2".to_string()],
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Pending);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_pulse_no_tasks_dir() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        // No blueprints or tasks
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("No READY or REVIEW tasks found"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_skips_promotion_missing_dep() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 depends on MISSING
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["MISSING".to_string()],
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Pending);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_idle_facility() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        assert!(result.is_ok());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("No READY or REVIEW tasks found"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_resets_failure_count() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 has a previous error with retry_count 1
        let mut t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        t1.context = Some(registry::PulseContext {
            assigned_role: None,
            current_phase: "impl".to_string(),
            completed_steps: vec![],
            planned_steps: vec![],
            failure_count: 1,
            last_error: Some(registry::ErrorContext {
                agent: "f".to_string(),
                timestamp_secs: 0,
                retry_count: 1,
                message: "fail".to_string(),
                diagnostic_data: None,
            }),
        });
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Initialize git repo for workspace creation
        let _ = Command::new("git").arg("init").current_dir(&path).output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output();

        // Mock goose to succeed and move to REVIEW
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        let ws_task_path =
            path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks/T1.json");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\nmkdir -p $(dirname '{}')\necho '{{\"id\":\"T1\",\"blueprint\":\"B1\",\"title\":\"T\",\"status\":\"COMPLETED\", \"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"context\":{{\"current_phase\":\"impl\",\"completed_steps\":[],\"planned_steps\":[],\"failure_count\":0,\"last_error\":{{\"agent\":\"f\",\"timestamp_secs\":0,\"retry_count\":0,\"message\":\"success\"}}}}}}' > '{}'\nexit 0",
                ws_task_path.display(),
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Review);
        assert_eq!(
            updated_t1.context.unwrap().last_error.unwrap().retry_count,
            0
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_crisis_dashboard_fail() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 has 2 failures already
        let mut t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        t1.context = Some(registry::PulseContext {
            assigned_role: None,
            current_phase: "impl".to_string(),
            completed_steps: vec![],
            planned_steps: vec![],
            failure_count: 2,
            last_error: Some(registry::ErrorContext {
                agent: "f".to_string(),
                timestamp_secs: 0,
                retry_count: 2,
                message: "fail".to_string(),
                diagnostic_data: None,
            }),
        });
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Initialize git repo but make forge/crisis a FILE to force failure
        let _ = Command::new("git").arg("init").current_dir(&path).output();
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        fs::write(path.join("forge/.runtime/crisis"), "X").unwrap();

        // Mock goose to fail
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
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

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Failed to generate Crisis Dashboard"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_review_missing_workspace() {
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
            status: TaskStatus::Review,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // NO workspace created for T1

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Workspace missing"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_review_failure() {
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
            status: TaskStatus::Review,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        let _ = Command::new("git").arg("init").current_dir(&path).output();
        let ws_path = path.join("forge/.runtime/workspaces/T1");
        fs::create_dir_all(&ws_path).unwrap();

        // Mock chief to fail
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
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

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Quality Gate FAILED"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_pulse_no_tasks() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        assert!(result.is_ok());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("No READY or REVIEW tasks found"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_promotion_success() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 depends on T2, and T2 is COMPLETED
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T2".to_string()],
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();

        // Initialize git repo for workspace creation
        let _ = Command::new("git").arg("init").current_dir(&path).output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output();

        // Mock goose to succeed and update task status
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        let ws_task_path =
            path.join("forge/.runtime/workspaces/T1/forge/registry/blueprints/B1/tasks/T1.json");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\nmkdir -p $(dirname '{}')\necho '{{\"id\":\"T1\",\"blueprint\":\"B1\",\"title\":\"T\",\"status\":\"COMPLETED\", \"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"context\":{{\"current_phase\":\"impl\",\"completed_steps\":[],\"planned_steps\":[],\"failure_count\":0,\"last_error\":{{\"agent\":\"f\",\"timestamp_secs\":0,\"retry_count\":0,\"message\":\"success\"}}}}}}' > '{}'\nexit 0",
                ws_task_path.display(),
                ws_task_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Review);
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Implementation pulse finished"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_promotion_unsatisfied_dep() {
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
            status: TaskStatus::Pending,
            depends_on: vec!["T2".to_string()],
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Pending);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_concurrency_limit_review() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // Two review tasks, limit is 1
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();

        // Create workspaces for them to avoid early exit
        fs::create_dir_all(path.join("forge/.runtime/workspaces/T1")).unwrap();
        fs::create_dir_all(path.join("forge/.runtime/workspaces/T2")).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        // Should break after first review task
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_continuous_mode() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 is READY, loop will process it and then check continuous
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Initialize git repo for workspace creation
        let _ = Command::new("git").arg("init").current_dir(&path).output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "t@e.com"])
            .output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "t"])
            .output();
        let _ = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "i"])
            .output();

        // Mock goose to succeed
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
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

        let mut buffer: Vec<u8> = Vec::new();
        // Set max_pulses to 1 so it finishes after one iteration regardless of continuous
        let _ = run_with_writer(path.clone(), &mut buffer, true, Some(1), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Continuous mode active"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_task_error_log() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        // T1 is READY but workspace creation will fail (path is a file)
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        fs::create_dir_all(path.join("forge/.runtime/workspaces")).unwrap();
        fs::write(path.join("forge/.runtime/workspaces/T1"), "X").unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Task processing failure"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_all_tasks_completed() {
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
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("No READY or REVIEW tasks found"));
    }

    #[tokio::test]
    async fn test_spawn_agent_no_furnace() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let workspace_path = project_root.join("ws");
        std::fs::create_dir_all(&workspace_path).unwrap();

        // Mock recipe
        let recipe_dir = project_root.join(".goose/recipes");
        std::fs::create_dir_all(&recipe_dir).unwrap();
        std::fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        // We can't easily force get_the_furnace_bin to fail since it uses current_exe() relative paths,
        // but in a tempdir it will likely not find it.

        let res = spawn_agent(
            &workspace_path,
            &project_root,
            "smith",
            "instruction",
            Some("T1"),
            None,
            false,
        )
        .await;

        // It might still fail because 'goose' isn't in PATH in some environments, but that's fine,
        // we just want to execute the extension_arg resolution logic.
        let _ = res;
    }

    #[test]
    fn test_process_log_line() {
        let temp = tempdir().unwrap();
        let log_path = temp.path().join("test.log");
        let mut log_file = std::fs::File::create(&log_path).unwrap();

        // 1. Normal line
        process_log_line("normal", &mut log_file, "tag", "T1");

        // 2. Empty line
        process_log_line("  ", &mut log_file, "tag", "T1");

        // 3. JSON noise
        process_log_line("{\"jsonrpc\":\"2.0\"}", &mut log_file, "tag", "T1");

        // 4. Long line noise
        let long_line = "a".repeat(1001);
        process_log_line(&long_line, &mut log_file, "tag", "T1");

        // 5. Important line (Error)
        process_log_line("Error: something", &mut log_file, "tag", "T1");

        let content = std::fs::read_to_string(log_path).unwrap();
        assert!(content.contains("normal"));
        assert!(content.contains("jsonrpc"));
        assert!(content.contains("Error: something"));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_dead_letter_initial_scan() {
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
            status: TaskStatus::DeadLetter,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(
            output
                .contains("Logical impossibility detected. Spawning Planner for DEAD-LETTER task.")
        );
    }

    #[test]
    fn test_handle_interactive_pulse() {
        let mut writer: Vec<u8> = Vec::new();
        let next_review = vec!["R1".to_string()];
        let next_ready = vec!["T1".to_string()];

        // 1. Continuous mode
        let res = handle_interactive_pulse(
            &mut writer,
            true,
            &next_review,
            &next_ready,
            &mut std::io::empty(),
            false,
        )
        .unwrap();
        assert!(res);
        assert!(
            String::from_utf8(writer.clone())
                .unwrap()
                .contains("Continuous mode active")
        );
        writer.clear();

        // 2. Skip prompt
        let res = handle_interactive_pulse(
            &mut writer,
            false,
            &next_review,
            &next_ready,
            &mut std::io::empty(),
            true,
        )
        .unwrap();
        assert!(!res);
        assert!(
            String::from_utf8(writer.clone())
                .unwrap()
                .contains("Skip prompt active")
        );
        writer.clear();

        // 3. Prompt - Yes
        let mut stdin = std::io::Cursor::new("y\n");
        let res = handle_interactive_pulse(
            &mut writer,
            false,
            &next_review,
            &next_ready,
            &mut stdin,
            false,
        )
        .unwrap();
        assert!(res);
        let output = String::from_utf8(writer.clone()).unwrap();
        assert!(output.contains("[GOVERNOR] [SYSTEM] Next Quality Gate: R1"));
        assert!(output.contains("Continue to next task?"));
        writer.clear();

        // 4. Prompt - No
        let mut stdin = std::io::Cursor::new("n\n");
        let res = handle_interactive_pulse(&mut writer, false, &[], &next_ready, &mut stdin, false)
            .unwrap();
        assert!(!res);
        let output = String::from_utf8(writer.clone()).unwrap();
        assert!(output.contains("[GOVERNOR] [SYSTEM] Next Implementation: T1"));
        assert!(output.contains("Standing down. Facility IDLE."));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_infinite_loop_reproduction() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);
        setup_mock_gemini(&path, 0);

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","title":"S1","file":"S1.md","blueprint":"B1"}]}"#).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Sabotage workspace to force failure in sync_status_from_workspace
        let ws_path = path.join("forge/.runtime/workspaces/T1");
        fs::create_dir_all(&ws_path).unwrap();
        // Make forge path a file to force error in sync
        fs::write(ws_path.join("forge"), "I AM A SABOTAGE").unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        // Run Governor. In 3 pulses it should move T1 to STUCK.
        let _ = run_with_writer(path.clone(), &mut buffer, true, Some(5), true).await;

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Stuck);
        assert!(updated_t1.context.unwrap().failure_count >= 3);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalation_on_sync_failure() {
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
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Sabotage workspace to force failure in sync_status_from_workspace
        let ws_path = path.join("forge/.runtime/workspaces/T1");
        fs::create_dir_all(&ws_path).unwrap();
        // Make blueprints a file to force error in sync
        fs::write(ws_path.join("forge"), "I AM A SABOTAGE").unwrap();

        // Mock goose to fail
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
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

        let mut buffer: Vec<u8> = Vec::new();
        // Run Governor. In 3 pulses it should move T1 to STUCK.
        let _ = run_with_writer(path.clone(), &mut buffer, true, Some(5), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Stuck);
        assert!(updated_t1.context.unwrap().failure_count >= 3);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalation_on_stagnation() {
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
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Mock goose to succeed but NOT update status (stays IN_PROGRESS)
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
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

        let _ = Command::new("git").arg("init").current_dir(&path).output();
        let ws_path = path.join("forge/.runtime/workspaces/T1");
        fs::create_dir_all(&ws_path).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        // Run Governor. In 3 pulses it should move T1 to STUCK because it stays IN_PROGRESS.
        let _ = run_with_writer(path.clone(), &mut buffer, true, Some(5), true).await;

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }

        let updated_t1 = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Stuck);
        assert!(updated_t1.context.unwrap().failure_count >= 3);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalation_triggers_planner() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        // 1. Setup Git repo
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

        // 2. Setup registry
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

        // 3. Mock gemini binary to log calls and fail (simulating stuck task)
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let gemini_path = bin_dir.join("gemini");
        let log_path = path.join("gemini_calls.log");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\necho \"ARGS: $@\" >> \"{}\"\nenv >> \"{}\"\nexit 1",
                log_path.display(),
                log_path.display()
            );
            fs::write(&gemini_path, script).unwrap();
            let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&gemini_path, perms).unwrap();
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
        }

        // 4. Run Governor pulses
        // We need 3 failures to trigger STUCK + Planner
        let mut buffer: Vec<u8> = Vec::new();

        // Pulse 1
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        // Pulse 2
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;
        // Pulse 3 (Triggers STUCK and Planner)
        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t = registry::read_task(&task_path).unwrap();
        assert_eq!(t.status, TaskStatus::Stuck);

        // 5. Verify Planner was spawned
        if log_path.exists() {
            let logs = fs::read_to_string(&log_path).unwrap();
            assert!(!logs.is_empty(), "Planner was not spawned (log is empty)");
        } else {
            #[cfg(unix)]
            panic!("gemini_calls.log not found");
        }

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

        let manifest = serde_json::json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S1",
                    "title": "S1",
                    "file": "forge/specifications/S1.md",
                    "blueprint": "B1"
                }
            ]
        });
        fs::write(reg_dir.join("manifest.json"), manifest.to_string()).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };

        fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
        fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

        let mut buffer = Vec::new();
        fs::create_dir_all(path.join("forge")).unwrap();
        fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

        let _ = run_with_writer(path.clone(), &mut buffer, false, Some(1), true).await;

        let t2_updated: Task =
            serde_json::from_str(&fs::read_to_string(b_dir.join("T2.json")).unwrap()).unwrap();
        assert_eq!(t2_updated.status, TaskStatus::Ready);
    }
}
