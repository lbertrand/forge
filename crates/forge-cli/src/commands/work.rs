use anyhow::{Result, anyhow};
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH, Instant, Duration};
use tokio::task::JoinSet;
use tokio::io::AsyncBufReadExt;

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

pub async fn run(cwd: PathBuf, continuous: bool) -> Result<()> {
    run_with_writer(cwd, &mut std::io::stdout(), continuous).await
}

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    continuous: bool,
) -> Result<()> {
    writeln!(writer, "[{}] [GOVERNOR] [SYSTEM] Facility Governor Active (Implementation Phase)", timestamp())?;

    // Configurable concurrency limit
    let concurrency_limit = 1;

    loop {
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

        // 2. Autonomous Task Promotion (PENDING -> READY)
        let mut promoted_count = 0;

        // Work on a clone of the keys to avoid borrow checker issues during updates
        let task_ids: Vec<String> = all_tasks.keys().cloned().collect();

        for id in task_ids {
            let (task, path) = all_tasks.get(&id).unwrap();

            if task.status == TaskStatus::Pending {
                let mut all_deps_satisfied = true;
                for dep_id in &task.depends_on {
                    if let Some((dep_task, _)) = all_tasks.get(dep_id) {
                        if dep_task.status != TaskStatus::Completed {
                            all_deps_satisfied = false;
                            break;
                        }
                    } else {
                        // Dependency missing? Treat as unsatisfied
                        all_deps_satisfied = false;
                        break;
                    }
                }

                if all_deps_satisfied {
                    writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Promoting to READY (Dependencies satisfied)",
                        timestamp(), id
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
            }
        }

        if promoted_count > 0 {
            writeln!(writer, "[{}] [GOVERNOR] [SYSTEM] Promoted {} tasks to READY.", timestamp(), promoted_count)?;
        }

        // Check for DEAD-LETTER tasks
        for (task, _) in all_tasks.values() {
            if task.status == TaskStatus::DeadLetter {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Progress HALTED. Logical impossibility detected. Revision required.",
                    timestamp(), task.id
                )?;
                escalate_dead_letter(&cwd, task, writer).await?;
            }
        }

        // 3. Discover tasks for current pulse
        let mut ready_tasks = Vec::new();
        let mut review_tasks = Vec::new();
        for (task, path) in all_tasks.values() {
            if task.status == TaskStatus::Ready || task.status == TaskStatus::InProgress {
                ready_tasks.push((task.clone(), path.clone()));
            } else if task.status == TaskStatus::Review {
                review_tasks.push((task.clone(), path.clone()));
            }
        }

        if ready_tasks.is_empty() && review_tasks.is_empty() {
            writeln!(writer, "[{}] [GOVERNOR] [SYSTEM] No READY or REVIEW tasks found. Facility IDLE.", timestamp())?;
            break;
        }

        // Prioritize REVIEW tasks (Quality Gate) over READY tasks (Implementation)
        review_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        ready_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));

        // PROCESS ALL TASKS SEQUENTIALLY
        let mut set = JoinSet::new();

        // 4. Process all REVIEW tasks
        for (task, path) in review_tasks {
            if set.len() >= concurrency_limit {
                break;
            }
            let cwd_clone = cwd.clone();
            set.spawn(async move { process_review_task(cwd_clone, task, path).await });
        }

        // 5. Process READY tasks if slots remain
        for (task, path) in ready_tasks {
            if set.len() >= concurrency_limit {
                break;
            }
            let cwd_clone = cwd.clone();
            set.spawn(async move { process_ready_task(cwd_clone, task, path).await });
        }

        while let Some(res) = set.join_next().await {
            match res {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => writeln!(writer, "[{}] [GOVERNOR] [ERROR] Task processing failure: {}", timestamp(), e)?,
                Err(e) => writeln!(writer, "[{}] [GOVERNOR] [PANIC] Worker panicked: {}", timestamp(), e)?,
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
                let tasks_dir = cwd.join("forge/registry/blueprints").join(blueprint_id).join("tasks");
                if tasks_dir.is_dir() {
                    for entry in std::fs::read_dir(tasks_dir)? {
                        let entry = entry?;
                        let path = entry.path();
                        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                            let task = registry::read_task(&path)?;
                            if task.status == TaskStatus::Review {
                                next_review.push(task.id);
                            } else if task.status == TaskStatus::Ready || task.status == TaskStatus::InProgress {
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
            writeln!(writer, "[{}] [GOVERNOR] [SYSTEM] Pulse complete. No more tasks found. Facility IDLE.", timestamp())?;
            break;
        }

        writeln!(writer, "\n[{}] [GOVERNOR] [SYSTEM] Pulse complete.", timestamp())?;
        
        if continuous {
            writeln!(writer, "[{}] [GOVERNOR] [SYSTEM] Continuous mode active. Proceeding to next pulse.", timestamp())?;
            continue;
        }

        if !next_review.is_empty() {
            writeln!(writer, "Next Quality Gate: {}", next_review[0])?;
        } else if !next_ready.is_empty() {
            writeln!(writer, "Next Implementation: {}", next_ready[0])?;
        }

        write!(writer, "[{}] [GOVERNOR] [SYSTEM] Continue to next task? (Y/n): ", timestamp())?;
        let _ = writer.flush();
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let choice = input.trim().to_lowercase();
        if choice == "n" || choice == "no" {
            writeln!(writer, "[{}] [GOVERNOR] [SYSTEM] Standing down. Facility IDLE.", timestamp())?;
            break;
        }
    }

    Ok(())
}

async fn process_ready_task(cwd: PathBuf, mut task: registry::Task, path: PathBuf) -> Result<()> {
    #[cfg(test)]
    if task.id == "PANIC_TASK" {
        panic!("Force panic for coverage");
    }

    println!("[{}] [GOVERNOR] [{}] Starting Implementation pulse", timestamp(), task.id);

    // Create Workspace if not exists
    let workspace_manager = WorkspaceManager::new(&cwd);
    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    let branch_name = format!("task/{}", task.id);

    if !workspace_path.exists() {
        if let Err(e) = workspace_manager.add_worktree(&branch_name, &workspace_path) {
            println!(
                "[{}] [GOVERNOR] [{}] FAILED to create workspace: {}",
                timestamp(), task.id, e
            );
            task.status = TaskStatus::Stuck;
            registry::write_task(&path, &task)?;
            return Err(e);
        }
    } else {
        println!(
            "[{}] [GOVERNOR] [{}] Workspace exists. Resuming implementation.",
            timestamp(), task.id
        );
        // PRE-FLIGHT SYNC: Bring metadata from workspace back to root before starting
        sync_status_from_workspace(&task, &path, &workspace_path)?;
        // Reload task after sync
        task = registry::read_task(&path)?;
    }

    // Transition to IN_PROGRESS in root registry
    task.status = TaskStatus::InProgress;
    registry::write_task(&path, &task)?;

    // Spawn Foreman Subagent
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "foreman", None, None).await;
    // STATUS HAND-BACK
    sync_status_from_workspace(&task, &path, &workspace_path)?;

    // Reload task state after sync to see what the agent actually did
    let final_task = registry::read_task(&path)?;

    // Check for logical impossibility immediately after pulse
    if final_task.findings.iter().any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE") {
        println!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY. Escalating to DEAD-LETTER.",
            timestamp(), task.id
        );
        let mut updated_task = final_task.clone();
        updated_task.status = TaskStatus::DeadLetter;
        registry::write_task(&path, &updated_task)?;
        return Ok(());
    }

    match result {
        Ok(_) => {
            if final_task.status == TaskStatus::InProgress {
                println!(
                    "[{}] [GOVERNOR] [{}] Pulse incomplete (Remaining: IN_PROGRESS). Reverting to READY.",
                    timestamp(), task.id
                );
                let mut updated_task = final_task.clone();
                updated_task.status = TaskStatus::Ready;
                registry::write_task(&path, &updated_task)?;
            } else {
                println!(
                    "[{}] [GOVERNOR] [{}] Implementation pulse finished (Status: {}).",
                    timestamp(), task.id, final_task.status
                );
                // Reset failure count on success
                let mut updated_task = final_task.clone();
                if let Some(err) = updated_task
                    .context
                    .as_mut()
                    .and_then(|ctx| ctx.last_error.as_mut())
                {
                    err.retry_count = 0;
                }
                registry::write_task(&path, &updated_task)?;
            }
            Ok(())
        }
        Err(e) => {
            println!("[{}] [GOVERNOR] [{}] Implementation pulse FAILED: {}", timestamp(), task.id, e);

            // FAILURE COUNTING (B0003-T03)
            let mut updated_task = registry::read_task(&path)?;

            let mut context = updated_task.context.clone().unwrap_or_default();
            let mut last_error = context.last_error.clone().unwrap_or_default();
            last_error.agent = "foreman".to_string();
            last_error.message = e.to_string();
            last_error.retry_count += 1;
            last_error.timestamp_secs = SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();

            let failure_count = last_error.retry_count;
            context.last_error = Some(last_error);
            updated_task.context = Some(context);

            if failure_count >= 3 {
                println!(
                    "[{}] [GOVERNOR] [{}] Task has failed {} times. Moving to STUCK.",
                    timestamp(), task.id, failure_count
                );
                updated_task.status = TaskStatus::Stuck;

                // Generate Crisis Dashboard (RE-28)
                match generate_crisis_dashboard(&cwd, &workspace_path, &updated_task) {
                    Ok(dashboard_path) => {
                        println!(
                            "[{}] [GOVERNOR] [{}] Crisis Dashboard generated at {}",
                            timestamp(), task.id, dashboard_path.display()
                        );
                        // Initiate Crisis Dialogue with Planner
                        let instruction = format!(
                            "CRISIS DIALOGUE: Task {} is STUCK. Review the Crisis Dashboard at {} and recommend a path forward.",
                            task.id,
                            dashboard_path.display()
                        );
                        let _ = spawn_agent(
                            &cwd,
                            &workspace_path,
                            &task.id,
                            "planner",
                            Some(&instruction),
                            None,
                        )
                        .await;
                    }
                    Err(dashboard_err) => {
                        println!(
                            "[{}] [GOVERNOR] [{}] Failed to generate Crisis Dashboard: {}",
                            timestamp(), task.id, dashboard_err
                        );
                    }
                }
            } else {
                println!(
                    "[{}] [GOVERNOR] [{}] Incrementing failure count ({} failures). Reverting to READY.",
                    timestamp(), task.id, failure_count
                );
                updated_task.status = TaskStatus::Ready; // Back to Ready for retry
            }

            registry::write_task(&path, &updated_task)?;
            Err(e)
        }
    }
}

async fn escalate_dead_letter<W: Write + Send + 'static>(
    cwd: &Path,
    task: &registry::Task,
    writer: &mut W,
) -> Result<()> {
    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    writeln!(writer, "[{}] [GOVERNOR] [{}] Spawning Planner for DEAD-LETTER task", timestamp(), task.id)?;
    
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
    ).await?;

    Ok(())
}

fn generate_crisis_dashboard(
    _project_root: &Path,
    workspace_path: &Path,
    task: &registry::Task,
) -> anyhow::Result<PathBuf> {
    let dashboard_path = workspace_path.join("crisis_dashboard.md");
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

async fn process_review_task(cwd: PathBuf, mut task: registry::Task, path: PathBuf) -> Result<()> {
    println!("[{}] [GOVERNOR] [{}] Starting Quality Gate", timestamp(), task.id);

    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    if !workspace_path.exists() {
        println!(
            "[{}] [GOVERNOR] [{}] ERROR: Workspace missing. Cannot run Quality Gate.",
            timestamp(), task.id
        );
        return Err(anyhow!("Workspace missing for review task {}", task.id));
    }

    // PRE-FLIGHT SYNC
    sync_status_from_workspace(&task, &path, &workspace_path)?;
    task = registry::read_task(&path)?;

    // Check for logical impossibility immediately after sync
    if task.findings.iter().any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE") {
        println!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review. Escalating to DEAD-LETTER.",
            timestamp(), task.id
        );
        let mut updated_task = task.clone();
        updated_task.status = TaskStatus::DeadLetter;
        registry::write_task(&path, &updated_task)?;
        return Ok(());
    }

    // Spawn Chief Subagent
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "chief", None, None).await;
    // STATUS HAND-BACK (Chief might move task to COMPLETED or back to READY/IN_PROGRESS for rework)
    sync_status_from_workspace(&task, &path, &workspace_path)?;

    match result {
        Ok(_) => {
            println!("[{}] [GOVERNOR] [{}] Quality Gate finished successfully.", timestamp(), task.id);
            // Reset failure count on success
            let mut updated_task = registry::read_task(&path)?;
            if let Some(err) = updated_task
                .context
                .as_mut()
                .and_then(|ctx| ctx.last_error.as_mut())
            {
                err.retry_count = 0;
            }
            registry::write_task(&path, &updated_task)?;
            Ok(())
        }
        Err(e) => {
            println!("[{}] [GOVERNOR] [{}] Quality Gate FAILED: {}", timestamp(), task.id, e);
            Err(e)
        }
    }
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
                timestamp(), task.id, task.status, workspace_task.status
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
    recipe: &str,
    extra_instruction: Option<&str>,
    timeout_minutes: Option<u64>,
) -> Result<()> {
    let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe));
    let recipe_content = std::fs::read_to_string(&recipe_path).unwrap_or_default();
    let agent_tag = recipe.to_uppercase();

    // Extract 'instructions:' from YAML (Slightly better approximation)
    let recipe_instructions = if let Some(idx) = recipe_content.find("instructions: |") {
        let content = &recipe_content[idx + 15..];
        // Clean up leading newlines and common indentation if any
        content.trim_start_matches('\n').trim_start_matches('\r')
    } else {
        ""
    };

    let base_instruction = match recipe {
        "foreman" => format!(
            "You are the Foreman for task {}.\n\
            Coordinate the technical swarm:\n\
            1. Spawn a 'smith' to implement.\n\
            2. Spawn 'inspector' and 'auditor' to verify.\n\
            3. Only move to REVIEW if ALL pass.",
            task_id
        ),

        "chief" => format!(
            "You are the Chief for task {}.\n\
            Perform the final Quality Gate:\n\
            1. Review the implementation, tests, and audit logs.\n\
            2. Prepare a Review Package for the Director.\n\
            3. If perfect, approve. If not, mandate REWORK.",
            task_id
        ),

        "planner" => format!(
            "You are the Planner for task {}.\n\
            Analyze technical blockers and recommend revisions to the blueprint.",
            task_id
        ),

        _ => format!("Execute instructions for {} on task {}", recipe, task_id),
    };

    let instruction = if let Some(extra) = extra_instruction {
        format!("{}\n\n{}", base_instruction, extra)
    } else {
        base_instruction
    };

    let contract_header = format!(
        "Task: {}\nWorkspace: {}\n\n",
        task_id,
        workspace_path.display()
    );

    let full_instruction = format!("{}{}", contract_header, instruction);

    // Resolve the furnace executable path (relative to the current forge-cli exe)
    let current_exe_res = std::env::current_exe();

    #[cfg(test)]
    let current_exe_res = if std::env::var("FORCE_CURRENT_EXE_FAIL").is_ok() {
        Err(std::io::Error::other("Mock error"))
    } else {
        current_exe_res
    };

    let extension_arg = if let Ok(mut furnace_exe) = current_exe_res {
        furnace_exe.set_file_name("the-furnace");

        let canonical_res = std::fs::canonicalize(furnace_exe);

        #[cfg(test)]
        let canonical_res = if std::env::var("FORCE_EXTENSION_FALLBACK").is_ok() {
            Err(std::io::Error::other("Mock error"))
        } else {
            canonical_res
        };

        if let Ok(furnace_exe_abs) = canonical_res {
            format!("{} --stdio", furnace_exe_abs.to_string_lossy())
        } else {
            "true".to_string() // Fallback for tests
        }
    } else {
        "true".to_string() // Fallback for tests
    };
        
            // Capture output to a log file in the workspace
            let log_path = workspace_path.join(format!(
                "agent_{}_{}.log",
                recipe,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            ));
        
            let log_file = std::fs::File::create(&log_path)?;
            let start_instant = Instant::now();
        
            let system_preview = if recipe_instructions.len() > 50 {
                format!("{}...", &recipe_instructions[..50].replace('\n', " "))
            } else {
                recipe_instructions.replace('\n', " ")
            };
        
            println!("[{}] [GOVERNOR] [{}] DELEGATING to {}...", timestamp(), task_id, agent_tag);
        
            let mut cmd = tokio::process::Command::new("goose");
            cmd.arg("run")
                .arg("-i").arg("-")
                .arg("--system").arg(recipe_instructions)
                .arg("--with-extension").arg(&extension_arg)
                .arg("--max-turns").arg("100")
                .arg("--no-session")
                .current_dir(workspace_path)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
        
            println!("[{}] [GOVERNOR] [{}] EXEC: goose run -i - --system \"{}\" --with-extension {}", 
                timestamp(), task_id, system_preview, extension_arg);
        
            let mut child = cmd.spawn()?;
        
            if let Some(mut stdin) = child.stdin.take() {
                use tokio::io::AsyncWriteExt;
                stdin.write_all(full_instruction.as_bytes()).await?;
            }
        
                let stdout = child.stdout.take().unwrap();
                let stderr = child.stderr.take().unwrap();
                let mut stdout_reader = Some(tokio::io::BufReader::new(stdout).lines());
                let mut stderr_reader = Some(tokio::io::BufReader::new(stderr).lines());
                let mut log_file_clone = log_file.try_clone()?;
            
                let timeout_duration = Duration::from_secs(timeout_minutes.unwrap_or(10) * 60);
                
                let pulse_start = Instant::now();
                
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
                                Ok(Some(l)) => process_log_line(&l, &mut log_file_clone, &agent_tag, task_id),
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
                                Ok(Some(l)) => process_log_line(&l, &mut log_file_clone, &agent_tag, task_id),
                                Ok(None) => stderr_reader = None, // EOF
                                Err(_) => stderr_reader = None,
                            }
                        }
                        status = child.wait() => {
                            let duration = start_instant.elapsed();
                            let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);
                            match status {
                                Ok(s) if s.success() => {
                                    println!("[{}] [{}] [{}] pulse COMPLETED (Duration: {})", timestamp(), agent_tag, task_id, duration_str);
                                    return Ok(());
                                }
                                Ok(s) => {
                                    println!("[{}] [{}] [{}] pulse FAILED (Status: {}, Duration: {})", timestamp(), agent_tag, task_id, s, duration_str);
                                    return Err(anyhow!("{} subagent exited with status: {}", recipe, s));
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
                                let _ = child.kill().await;
                                println!("[{}] [GOVERNOR] [{}] {} subagent TIMEOUT after {} minutes", timestamp(), task_id, agent_tag, timeout_duration.as_secs() / 60);
                                return Err(anyhow!("{} subagent timed out after {} minutes", recipe, timeout_duration.as_secs() / 60));
                            }
                        }
                    }
                }
            }        
        fn process_log_line(line: &str, log_file: &mut std::fs::File, agent_tag: &str, task_id: &str) {
            use std::io::Write;
            let _ = writeln!(log_file, "{}", line);
            
            let trimmed = line.trim();
            if trimmed.is_empty() { return; }
            
            // TEMPORARY: NO FILTERING to debug silence
            println!("[{}] [{}] [{}] {}", timestamp(), agent_tag, task_id, trimmed);
        }
        

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn setup_test_recipes(path: &Path) {
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("foreman.yaml"), "{}").unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "{}").unwrap();
        fs::write(recipe_dir.join("inspector.yaml"), "{}").unwrap();
        fs::write(recipe_dir.join("auditor.yaml"), "{}").unwrap();
        fs::write(recipe_dir.join("chief.yaml"), "{}").unwrap();
        fs::write(recipe_dir.join("planner.yaml"), "{}").unwrap();
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_processes_ready_task() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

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
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        // 2. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        // 3. Mock goose binary
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, "#!/bin/sh\nexit 0").unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 0").unwrap();

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 4. Run Governor
        let mut buffer = Vec::new();
        drop(_guard);
        run_with_writer(path.clone(), &mut buffer, true).await.unwrap();

        // 5. Verify task status was updated (reverted to READY because mock pulse is incomplete)
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
        // 6. Verify worktree was created
        assert!(path.join("forge/workspaces").join(task_id).exists());

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_concurrency_limit() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B0001","title":"S1","file":"S1.md"}]}"#).unwrap();

        // Create 3 READY tasks
        for i in 1..=3 {
            let task = Task {
                id: format!("T{}", i),
                blueprint: "B0001".to_string(),
                status: TaskStatus::Ready,
                ..Default::default()
            };
            registry::write_task(&b_dir.join(format!("tasks/T{}.json", i)), &task).unwrap();
        }

        // 2. Mock goose binary to hang slightly to test concurrency
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, "#!/bin/sh\nsleep 0.1\nexit 0").unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@timeout /t 1 >nul\n@exit /b 0").unwrap();

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 3. Run Governor
        let mut buffer = Vec::new();
        drop(_guard);
        let result = run_with_writer(path.clone(), &mut buffer, true).await;
        assert!(result.is_ok());

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_stuck_after_three_failures() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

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
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        // 2. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task_id = "B0001-T01";
        let mut task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        // 3. Mock goose binary to FAIL
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 1").unwrap();

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 4. Run Governor 1st time
        let mut buffer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, true).await;
        task = registry::read_task(&task_path).unwrap();
        assert_eq!(task.status, TaskStatus::Ready); // Should be back to READY
        assert_eq!(
            task.context
                .as_ref()
                .and_then(|c| c.last_error.as_ref())
                .map(|e| e.retry_count)
                .unwrap_or(0),
            1
        );

        // 5. Run Governor 2nd time
        let _ = run_with_writer(path.clone(), &mut buffer, true).await;
        task = registry::read_task(&task_path).unwrap();
        assert_eq!(task.status, TaskStatus::Ready);
        assert_eq!(
            task.context
                .as_ref()
                .and_then(|c| c.last_error.as_ref())
                .map(|e| e.retry_count)
                .unwrap_or(0),
            2
        );

        // 6. Run Governor 3rd time
        let _ = run_with_writer(path.clone(), &mut buffer, true).await;
        task = registry::read_task(&task_path).unwrap();
        assert_eq!(task.status, TaskStatus::Stuck);
        assert_eq!(
            task.context
                .as_ref()
                .and_then(|c| c.last_error.as_ref())
                .map(|e| e.retry_count)
                .unwrap_or(0),
            3
        );

        // Verify Crisis Dashboard was created
        let workspace_path = path.join("forge/workspaces").join(task_id);
        assert!(workspace_path.join("crisis_dashboard.md").exists());
        let dashboard_content =
            fs::read_to_string(workspace_path.join("crisis_dashboard.md")).unwrap();
        assert!(dashboard_content.contains("# CRISIS DASHBOARD: TASK B0001-T01"));
        assert!(dashboard_content.contains("## Status: STUCK (3 failures)"));

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_on_logical_impossibility() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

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
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        // 2. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        // 3. Mock goose binary to simulate sub-agent adding a 'LOGICALLY_IMPOSSIBLE' finding
        // We do this by having the mock write to the task file in the workspace
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");

        let workspace_path = path.join("forge/workspaces").join(task_id);
        let ws_task_path = workspace_path
            .join("forge/registry/blueprints/B0001/tasks")
            .join(format!("{}.json", task_id));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\n\
                mkdir -p $(dirname {})\n\
                echo '{{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"Test Task\",\"status\":\"IN_PROGRESS\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"foreman\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"Impossible!\"}}]}}' > {}\n\
                exit 0",
                ws_task_path.display(),
                task_id,
                ws_task_path.display()
            );
            fs::write(&goose_path, script).unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        {
            let script = format!(
                "@echo off\n\
                mkdir \"{}\" 2>nul\n\
                echo {{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"Test Task\",\"status\":\"IN_PROGRESS\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"foreman\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"Impossible!\"}}]}} > \"{}\"\n\
                exit /b 0",
                ws_task_path.parent().unwrap().display(),
                task_id,
                ws_task_path.display()
            );
            fs::write(&goose_path.with_extension("bat"), script).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 4. Run Governor Pulse 1
        let mut buffer = Vec::new();
        run_with_writer(path.clone(), &mut buffer, true).await.unwrap();

        // 5. Verify task status was updated to DEAD-LETTER
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::DeadLetter);

        // 6. Run Governor Pulse 2 (Should pick up DEAD-LETTER and spawn planner)
        run_with_writer(path.clone(), &mut buffer, true).await.unwrap();

        // 7. Verify planner was spawned
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Spawning Planner for DEAD-LETTER task"));

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_escalates_to_dead_letter_on_logical_impossibility_during_review() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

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
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        // 2. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        // 3. Mock goose binary to simulate sub-agent adding a 'LOGICALLY_IMPOSSIBLE' finding
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");

        let workspace_path = path.join("forge/workspaces").join(task_id);
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();
        let ws_task_path = ws_task_dir.join(format!("{}.json", task_id));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = format!(
                "#!/bin/sh\n\
                echo '{{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"Test Task\",\"status\":\"REVIEW\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"chief\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"Impossible!\"}}]}}' > {}\n\
                exit 0",
                task_id,
                ws_task_path.display()
            );
            fs::write(&goose_path, script).unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        {
            let script = format!(
                "@echo off\n\
                echo {{\"id\":\"{}\",\"blueprint\":\"B0001\",\"title\":\"Test Task\",\"status\":\"REVIEW\",\"depends_on\":[],\"blocks\":[],\"ears_requirements\":[],\"findings\":[{{\"agent\":\"chief\",\"timestamp_secs\":0,\"verdict\":\"LOGICALLY_IMPOSSIBLE\",\"details\":\"Impossible!\"}}]}} > \"{}\"\n\
                exit /b 0",
                task_id,
                ws_task_path.display()
            );
            fs::write(&goose_path.with_extension("bat"), script).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 4. Run Governor Pulse 1
        let mut buffer = Vec::new();
        run_with_writer(path.clone(), &mut buffer, true).await.unwrap();

        // 5. Verify task status was updated to DEAD-LETTER
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::DeadLetter);

        // 6. Run Governor Pulse 2
        run_with_writer(path.clone(), &mut buffer, true).await.unwrap();
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Spawning Planner for DEAD-LETTER task"));

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_handles_missing_dependency() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // Task 1: PENDING (depends on NON_EXISTENT)
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["NON_EXISTENT".to_string()],
            ..Default::default()
        };
        let t1_path = b_dir.join("tasks/T1.json");
        registry::write_task(&t1_path, &t1).unwrap();

        // 2. Run Governor
        let mut buffer = Vec::new();
        run_with_writer(path.clone(), &mut buffer, true).await.unwrap();

        // 3. Verify task 1 remains PENDING
        let updated_t1 = registry::read_task(&t1_path).unwrap();
        assert_eq!(updated_t1.status, TaskStatus::Pending);
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_skips_if_no_tasks_dir() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

        // 1. Setup registry but NO tasks dir
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(&b_dir).unwrap(); // No tasks dir

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // 2. Run Governor
        let mut buffer = Vec::new();
        let result = run_with_writer(path.clone(), &mut buffer, true).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_governor_fails_if_workspace_creation_fails() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_recipes(&path);

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &task).unwrap();

        // Make it fail to create workspace
        let workspace_base = path.join("forge/workspaces");
        fs::create_dir_all(&workspace_base).unwrap();
        fs::write(workspace_base.join("T1"), "Not a directory").unwrap();

        // 2. Run Governor
        let mut buffer = Vec::new();
        let _ = run_with_writer(path.clone(), &mut buffer, true).await;

        // 3. Verify task status moved to STUCK
        let updated_task = registry::read_task(&b_dir.join("tasks/T1.json")).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Stuck);
    }

    #[tokio::test]
    async fn test_spawn_agent_unknown_recipe() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("unknown.yaml"), "{}").unwrap();

        // Mock goose binary
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, "#!/bin/sh\nexit 0").unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 0").unwrap();

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        drop(_guard);
        let result = spawn_agent(&path, &path, "T1", "unknown", None, None).await;
        assert!(result.is_ok());

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }
}
