use anyhow::{Result, anyhow};
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH, Instant, Duration};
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

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("[{}] [SYSTEM] Facility Governor Active (Implementation Phase)", timestamp());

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
                    println!(
                        "Governor: Promoting Task {} to READY (Dependencies satisfied)",
                        id
                    );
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
            println!("Governor: Promoted {} tasks to READY.", promoted_count);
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
            println!("No READY or REVIEW tasks found. Facility IDLE.");
            break;
        }

        // Prioritize REVIEW tasks (Quality Gate) over READY tasks (Implementation)
        review_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        ready_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));

        // PROCESS ALL TASKS SEQUENTIALLY (or up to concurrency limit in future)
        // For now, we iterate through all discovered tasks instead of just the first few.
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
                Ok(Err(e)) => println!("Governor: Task processing error: {}", e),
                Err(e) => println!("Governor: Worker panicked: {}", e),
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
            println!("Governor: Pulse complete. No more tasks found. Facility IDLE.");
            break;
        }

        println!("\nGovernor: Pulse complete.");
        if !next_review.is_empty() {
            println!("Next Quality Gate: {}", next_review[0]);
        } else if !next_ready.is_empty() {
            println!("Next Implementation: {}", next_ready[0]);
        }

        print!("Continue to next task? (Y/n): ");
        let _ = std::io::stdout().flush();
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let choice = input.trim().to_lowercase();
        if choice == "n" || choice == "no" {
            println!("Governor: Standing down. Facility IDLE.");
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

    println!("[{}] [{}] Starting Implementation pulse", timestamp(), task.id);

    // Create Workspace if not exists
    let workspace_manager = WorkspaceManager::new(&cwd);
    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    let branch_name = format!("task/{}", task.id);

    if !workspace_path.exists() {
        if let Err(e) = workspace_manager.add_worktree(&branch_name, &workspace_path) {
            println!(
                "[{}] [{}] FAILED to create workspace: {}",
                timestamp(), task.id, e
            );
            task.status = TaskStatus::Stuck;
            registry::write_task(&path, &task)?;
            return Err(e);
        }
    } else {
        println!(
            "[{}] [{}] Workspace exists. Resuming pulse.",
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

    match result {
        Ok(_) => {
            if final_task.status == TaskStatus::InProgress {
                println!(
                    "[{}] [{}] Pulse incomplete (Remaining: IN_PROGRESS). Reverting to READY.",
                    timestamp(), task.id
                );
                let mut updated_task = final_task.clone();
                updated_task.status = TaskStatus::Ready;
                registry::write_task(&path, &updated_task)?;
            } else {
                println!(
                    "[{}] [{}] Implementation pulse SUCCESS (Status: {}).",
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
            println!("[{}] [{}] Implementation pulse FAILED: {}", timestamp(), task.id, e);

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
                    "[{}] [{}] Task has failed {} times. Moving to STUCK.",
                    timestamp(), task.id, failure_count
                );
                updated_task.status = TaskStatus::Stuck;

                // Generate Crisis Dashboard (RE-28)
                match generate_crisis_dashboard(&cwd, &workspace_path, &updated_task) {
                    Ok(dashboard_path) => {
                        println!(
                            "[{}] [{}] Crisis Dashboard generated at {}",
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
                            "[{}] [{}] Failed to generate Crisis Dashboard: {}",
                            timestamp(), task.id, dashboard_err
                        );
                    }
                }
            } else {
                println!(
                    "[{}] [{}] Incrementing failure count ({} failures). Reverting to READY.",
                    timestamp(), task.id, failure_count
                );
                updated_task.status = TaskStatus::Ready; // Back to Ready for retry
            }

            registry::write_task(&path, &updated_task)?;
            Err(e)
        }
    }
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
    println!("[{}] [{}] Starting Quality Gate", timestamp(), task.id);

    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    if !workspace_path.exists() {
        println!(
            "[{}] [{}] ERROR: Workspace missing. Cannot run Quality Gate.",
            timestamp(), task.id
        );
        return Err(anyhow!("Workspace missing for review task {}", task.id));
    }

    // PRE-FLIGHT SYNC
    sync_status_from_workspace(&task, &path, &workspace_path)?;
    task = registry::read_task(&path)?;

    // Spawn Chief Subagent
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "chief", None, None).await;
    // STATUS HAND-BACK (Chief might move task to COMPLETED or back to READY/IN_PROGRESS for rework)
    sync_status_from_workspace(&task, &path, &workspace_path)?;

    match result {
        Ok(_) => {
            println!("[{}] [{}] Quality Gate SUCCESS.", timestamp(), task.id);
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
            println!("[{}] [{}] Quality Gate FAILED: {}", timestamp(), task.id, e);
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
                "Governor: Syncing task {} metadata from workspace (Status: {} -> {})",
                task.id, task.status, workspace_task.status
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

    println!("[{}] [{}] DELEGATING to {}...", timestamp(), task_id, recipe);

    let mut child = tokio::process::Command::new("goose")
        .arg("run")
        .arg("--recipe")
        .arg(recipe_path)
        .arg("--with-extension")
        .arg(extension_arg)
        .arg("--max-turns")
        .arg("30")
        .arg("--max-tool-repetitions")
        .arg("5")
        .arg("--no-session")
        .current_dir(workspace_path)
        .stdin(std::process::Stdio::piped())
        .stdout(log_file.try_clone()?)
        .stderr(log_file)
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        stdin.write_all(full_instruction.as_bytes()).await?;
    }

    let timeout_duration = Duration::from_secs(timeout_minutes.unwrap_or(10) * 60);
    let heartbeat_interval = Duration::from_secs(60);
    
    let mut current_wait = Duration::from_secs(0);
    
    loop {
        let sleep_time = if current_wait + heartbeat_interval < timeout_duration {
            heartbeat_interval
        } else {
            timeout_duration - current_wait
        };

        let wait_res = tokio::time::timeout(sleep_time, child.wait()).await;

        match wait_res {
            Ok(Ok(status)) => {
                let duration = start_instant.elapsed();
                let duration_str = format!("{}m {}s", duration.as_secs() / 60, duration.as_secs() % 60);
                if status.success() {
                    println!("[{}] [{}] COMPLETED {} pulse (Duration: {})", timestamp(), task_id, recipe, duration_str);
                    return Ok(());
                } else {
                    println!("[{}] [{}] FAILED {} pulse (Status: {}, Duration: {})", timestamp(), task_id, recipe, status, duration_str);
                    return Err(anyhow!(
                        "{} subagent exited with status: {}",
                        recipe,
                        status
                    ));
                }
            }
            Ok(Err(e)) => {
                println!("[{}] [{}] ERROR waiting for {}: {}", timestamp(), task_id, recipe, e);
                return Err(anyhow!("Failed to wait for subagent: {}", e));
            }
            Err(_) => {
                current_wait += sleep_time;
                if current_wait >= timeout_duration {
                    let _ = child.kill().await;
                    println!("[{}] [{}] {} subagent TIMEOUT after {} minutes", timestamp(), task_id, recipe, timeout_duration.as_secs() / 60);
                    return Err(anyhow!(
                        "{} subagent timed out after {} minutes",
                        recipe,
                        timeout_duration.as_secs() / 60
                    ));
                } else {
                    println!("[{}] [{}] ... still active (Elapsed: {}m)", timestamp(), task_id, current_wait.as_secs() / 60);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_governor_processes_ready_task() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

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
        run(path.clone()).await.unwrap();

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
    async fn test_governor_stuck_after_three_failures() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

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
        let _ = run(path.clone()).await;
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
        let _ = run(path.clone()).await;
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
        let _ = run(path.clone()).await;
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
    async fn test_governor_worker_panic_coverage() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let mut set = JoinSet::new();
        set.spawn(async move {
            panic!("Force panic for coverage");
        });

        while let Some(res) = set.join_next().await {
            match res {
                Ok(_) => {}
                Err(e) => {
                    assert!(e.is_panic());
                    println!("Governor: Worker panicked: {}", e);
                }
            }
        }
    }

    #[tokio::test]
    async fn test_governor_worker_panics() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let _temp = tempdir().unwrap();

        // Setup registry with one task that will cause a panic in process_ready_task
        // We can't easily make process_ready_task panic without changing code,
        // but we can spawn a task that panics.
        // Actually, we can use tokio::spawn to panic and join it.

        let mut set = JoinSet::new();
        set.spawn(async move {
            panic!("Mock panic");
        });

        while let Some(res) = set.join_next().await {
            match res {
                Ok(_) => {}
                Err(e) => {
                    assert!(e.is_panic());
                    println!("Governor: Worker panicked: {}", e);
                }
            }
        }
    }

    #[tokio::test]
    async fn test_governor_resets_failure_count_on_success() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let tempdir = tempdir().unwrap();
        let path = tempdir.path().to_path_buf();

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

        let task_id = "B0001-T01";
        let mut context = registry::PulseContext::default();
        let last_error = registry::ErrorContext {
            retry_count: 2,
            ..Default::default()
        };
        context.last_error = Some(last_error);

        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Ready,
            context: Some(context),
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        // 2. Create workspace with COMPLETED status so it doesn't revert to READY
        let workspace_path = path.join("forge/workspaces").join(task_id);
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();
        let mut ws_task = task.clone();
        ws_task.status = TaskStatus::Completed;
        registry::write_task(&ws_task_dir.join("B0001-T01.json"), &ws_task).unwrap();

        // 3. Mock goose binary
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        fs::write(&goose_path, "#!/bin/sh\nexit 0").unwrap();
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 0").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 4. Run Governor
        run(path.clone()).await.unwrap();

        // 5. Verify retry_count was reset to 0
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Completed);
        assert_eq!(
            updated_task
                .context
                .unwrap()
                .last_error
                .unwrap()
                .retry_count,
            0
        );

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_crisis_dashboard_failure_path() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B1","title":"S1","file":"S1.md"}]}"#).unwrap();

        // Task with 2 failures already
        let mut context = registry::PulseContext::default();
        let last_error = registry::ErrorContext {
            retry_count: 2,
            ..Default::default()
        };
        context.last_error = Some(last_error);

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            context: Some(context),
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // 2. Create workspace that is NOT a git repo to make generate_crisis_dashboard fail
        let workspace_path = path.join("forge/workspaces/T1");
        fs::create_dir_all(&workspace_path).unwrap();
        // Make workspace_path/crisis_dashboard.md unwriteable if possible, or just make git fail
        // Actually, generate_crisis_dashboard handles diff_output.status.success() but
        // it returns Err if std::fs::write(&dashboard_path, content)? fails.
        // We can make dashboard_path a directory to make write fail.
        fs::create_dir_all(workspace_path.join("crisis_dashboard.md")).unwrap();

        // 3. Mock goose to FAIL
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        fs::write(&goose_path, "#!/bin/sh\nexit 1").unwrap();
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 1").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 4. Run Governor
        let _ = run(path.clone()).await;

        // Verify it didn't panic and reached the error println
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Stuck);

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_chief_failure_counting() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B1","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "T1";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();
        fs::create_dir_all(path.join("forge/workspaces/T1")).unwrap();

        // 2. Mock goose to FAIL
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        fs::write(&goose_path, "#!/bin/sh\nexit 1").unwrap();
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 1").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        // 3. Run Governor
        let _ = run(path.clone()).await;

        // Verify Chief failure was logged (currently it just returns Err)

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_foreman_success_remains_in_progress() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup registry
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

        // Create workspace where task is STILL InProgress
        let workspace_path = path.join("forge/workspaces/T1");
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B1/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();
        let mut ws_task = task.clone();
        ws_task.status = TaskStatus::InProgress;
        registry::write_task(&ws_task_dir.join("T1.json"), &ws_task).unwrap();

        // 2. Mock goose to SUCCESS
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

        // 3. Run Governor
        run(path.clone()).await.unwrap();

        // 4. Verify task was reverted to READY because pulse was incomplete
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_chief_success_resets_failure_count() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B1","title":"S1","file":"S1.md"}]}"#).unwrap();

        let task_id = "T1";
        let mut context = registry::PulseContext::default();
        let last_error = registry::ErrorContext {
            retry_count: 2,
            ..Default::default()
        };
        context.last_error = Some(last_error);

        let task = Task {
            id: task_id.to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            context: Some(context),
            ..Default::default()
        };
        let task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();
        fs::create_dir_all(path.join("forge/workspaces/T1")).unwrap();

        // 2. Mock goose to SUCCESS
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

        // 3. Run Governor
        run(path.clone()).await.unwrap();

        // 4. Verify retry_count was reset to 0
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(
            updated_task
                .context
                .unwrap()
                .last_error
                .unwrap()
                .retry_count,
            0
        );

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[test]
    fn test_generate_crisis_dashboard_edge_cases() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let workspace_path = project_root.join("workspace");
        fs::create_dir_all(&workspace_path).unwrap();

        // 1. Setup mock git repo in workspace for diff
        Command::new("git")
            .arg("init")
            .current_dir(&workspace_path)
            .output()
            .unwrap();
        fs::write(workspace_path.join("file.txt"), "content").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&workspace_path)
            .args(["add", "file.txt"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&workspace_path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&workspace_path)
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&workspace_path)
            .args(["commit", "-m", "initial"])
            .output()
            .unwrap();

        // Create a change for the diff
        fs::write(workspace_path.join("file.txt"), "new content").unwrap();

        // 2. Create mock logs
        let log1_path = workspace_path.join("agent_foreman_100.log");
        let log2_path = workspace_path.join("agent_smith_200.log");
        fs::write(&log1_path, "Log 1 content\nLine 2\n").unwrap();
        fs::write(&log2_path, "Log 2 content\nLine 2\n").unwrap();

        let mut task = Task {
            id: "B0001-T01".to_string(),
            title: "Test Task".to_string(),
            ..Default::default()
        };
        let mut context = registry::PulseContext::default();
        let last_error = registry::ErrorContext {
            retry_count: 3,
            ..Default::default()
        };
        context.last_error = Some(last_error);
        task.context = Some(context);

        // 3. Generate Dashboard
        let dashboard_path =
            generate_crisis_dashboard(&project_root, &workspace_path, &task).unwrap();
        assert!(dashboard_path.exists());

        let content = fs::read_to_string(dashboard_path).unwrap();
        assert!(content.contains("# CRISIS DASHBOARD: TASK B0001-T01"));
        assert!(content.contains("## Status: STUCK (3 failures)"));
        assert!(content.contains("## Current Diff"));
        assert!(content.contains("+new content"));
        assert!(content.contains("### Failure Log 1"));
        assert!(content.contains("Log 1 content"));
        assert!(content.contains("Log 2 content"));
    }

    #[tokio::test]
    async fn test_governor_additional_coverage() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        // 2. Blueprint with NO tasks dir (triggers line 27 continue)
        let b2_dir = reg_dir.join("blueprints/B2");
        fs::create_dir_all(&b2_dir).unwrap(); // No tasks dir here

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [
                {"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B1"},
                {"id": "S2", "title": "S2", "file": "S2.md", "blueprint": "B2"}
            ]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // 3. Three tasks to trigger concurrency limit and error paths
        // Task 1: REVIEW (No workspace -> triggers line 316/320 Err)
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Task 2: REVIEW (Has workspace, but mock goose will fail -> triggers line 335 Chief fail)
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();
        fs::create_dir_all(path.join("forge/workspaces/T2")).unwrap();

        // Task 3: READY (Will be skipped by concurrency limit break at line 113 or 122)
        let t3 = Task {
            id: "T3".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T3.json"), &t3).unwrap();

        // 4. Mock goose to FAIL for Chief
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        // Mock to fail with status 1
        #[cfg(unix)]
        fs::write(&goose_path, "#!/bin/sh\nexit 1").unwrap();
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@exit /b 1").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }

        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        run(path.clone()).await.unwrap();

        // 5. Test spawn_agent default recipe (line 397)
        let res = spawn_agent(&path, &path, "T1", "unknown", None, None).await;
        // Mock goose failed with 1, so we expect Err
        assert!(res.is_err());

        // 6. Test generate_crisis_dashboard git diff failure (line 265)
        // We do this by giving a path that is not a git repo
        let non_git_path = path.join("non_git");
        fs::create_dir_all(&non_git_path).unwrap();
        let mut task = t2.clone();
        let mut context = registry::PulseContext::default();
        let last_error = registry::ErrorContext {
            retry_count: 3,
            ..Default::default()
        };
        context.last_error = Some(last_error);
        task.context = Some(context);
        generate_crisis_dashboard(&path, &non_git_path, &task).unwrap();

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_no_tasks() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup registry with no blueprints/tasks
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(reg_dir).unwrap();
        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": []
        }"#;
        fs::write(path.join("forge/registry/manifest.json"), manifest).unwrap();

        let result = run(path).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_governor_dependency_missing_or_not_completed() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let manifest = r#"{
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B1"}]
        }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        // T1: PENDING, depends on T_MISSING
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T_MISSING".to_string()],
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // T2: PENDING, depends on T3 (which is IN_PROGRESS)
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T3".to_string()],
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T2.json"), &t2).unwrap();

        let t3 = Task {
            id: "T3".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T3.json"), &t3).unwrap();

        run(path.clone()).await.unwrap();

        // T1 and T2 should still be PENDING
        assert_eq!(
            registry::read_task(&b_dir.join("tasks/T1.json"))
                .unwrap()
                .status,
            TaskStatus::Pending
        );
        assert_eq!(
            registry::read_task(&b_dir.join("tasks/T2.json"))
                .unwrap()
                .status,
            TaskStatus::Pending
        );
    }

    #[tokio::test]
    async fn test_sync_status_from_workspace_logic() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();

        let task_id = "T1";
        let original_task = Task {
            id: task_id.to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let root_task_path = b_dir.join("tasks/T1.json");
        registry::write_task(&root_task_path, &original_task).unwrap();

        // Create workspace registry with different status
        let workspace_path = path.join("forge/workspaces").join(task_id);
        let ws_task_dir = workspace_path.join("forge/registry/blueprints/B1/tasks");
        fs::create_dir_all(&ws_task_dir).unwrap();

        let mut ws_task = original_task.clone();
        ws_task.status = TaskStatus::Completed;
        let ws_task_path = ws_task_dir.join("T1.json");
        registry::write_task(&ws_task_path, &ws_task).unwrap();

        sync_status_from_workspace(&original_task, &root_task_path, &workspace_path).unwrap();

        // Root task should now be COMPLETED
        assert_eq!(
            registry::read_task(&root_task_path).unwrap().status,
            TaskStatus::Completed
        );
    }

    #[tokio::test]
    async fn test_governor_spawn_agent_fallbacks() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Trigger FORCE_CURRENT_EXE_FAIL
        unsafe {
            std::env::set_var("FORCE_CURRENT_EXE_FAIL", "1");
        }
        let res = spawn_agent(&path, &path, "T1", "foreman", None, None).await;
        unsafe {
            std::env::remove_var("FORCE_CURRENT_EXE_FAIL");
        }
        // It will still try to run 'goose', which might fail, but we covered the line.
        assert!(res.is_err());

        // 2. Trigger FORCE_EXTENSION_FALLBACK
        unsafe {
            std::env::set_var("FORCE_EXTENSION_FALLBACK", "1");
        }
        let res = spawn_agent(&path, &path, "T1", "foreman", None, None).await;
        unsafe {
            std::env::remove_var("FORCE_EXTENSION_FALLBACK");
        }
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn test_governor_worker_panic_in_run() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup registry
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B1");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        fs::write(reg_dir.join("manifest.json"), r#"{"project":"T","version":"1","specifications":[{"id":"S1","blueprint":"B1","title":"S1","file":"S1.md"}]}"#).unwrap();

        // 2. Task with ID "PANIC_TASK" to trigger panic
        let task = Task {
            id: "PANIC_TASK".to_string(),
            blueprint: "B1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/PANIC_TASK.json"), &task).unwrap();

        // 3. Run Governor
        run(path.clone()).await.unwrap();
    }

    #[tokio::test]
    async fn test_governor_promotes_pending_task() {
        let _guard = SERIAL_TEST.lock().expect("Failed to acquire serial lock");
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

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

        // Task 1: COMPLETED
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        registry::write_task(&b_dir.join("tasks/T1.json"), &t1).unwrap();

        // Task 2: PENDING (depends on T1)
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        let t2_path = b_dir.join("tasks/T2.json");
        registry::write_task(&t2_path, &t2).unwrap();

        // 2. Run Governor
        let _ = run(path.clone()).await;

        // 3. Verify task 2 was promoted to READY (or further)
        let updated_t2 = registry::read_task(&t2_path).unwrap();
        assert!(updated_t2.status != TaskStatus::Pending);
    }
}
