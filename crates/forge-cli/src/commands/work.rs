use anyhow::{Result, anyhow};
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::task::JoinSet;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Facility Governor Active (Implementation Phase)");

    // Configurable concurrency limit
    let concurrency_limit = 1;

    // TODO: Implement watcher for true daemon mode
    loop {
        let processed = pulse(cwd.clone()).await?;
        if !processed {
            println!("No active tasks. Facility IDLE.");
            break; // Exit loop if nothing to do
        }
        // Brief pause between loops to prevent tight-looping
        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
    }

    Ok(())
}

/// Executes a single pass of the Governor pulse.
/// Returns true if any tasks were discovered (even if they failed).
pub async fn pulse(cwd: PathBuf) -> Result<bool> {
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
                    all_deps_satisfied = false;
                    break;
                }
            }

            if all_deps_satisfied {
                println!("Governor: Promoting Task {} to READY", id);
                let mut updated_task = task.clone();
                updated_task.status = TaskStatus::Ready;
                registry::write_task(path, &updated_task)?;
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
        return Ok(false);
    }

    // Prioritize REVIEW tasks (Quality Gate) over READY tasks (Implementation)
    review_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    ready_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));

    let mut set = JoinSet::new();
    let concurrency_limit = 1;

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

    Ok(true)
}

async fn process_ready_task(cwd: PathBuf, mut task: registry::Task, path: PathBuf) -> Result<()> {
    println!("Governor: Starting Implementation for Task {}", task.id);

    // Create Workspace if not exists
    let workspace_manager = WorkspaceManager::new(&cwd);
    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    let branch_name = format!("task/{}", task.id);

    if !workspace_path.exists() {
        if let Err(e) = workspace_manager.add_worktree(&branch_name, &workspace_path) {
            println!(
                "Governor: Failed to create workspace for {}: {}",
                task.id, e
            );
            task.status = TaskStatus::Stuck;
            registry::write_task(&path, &task)?;
            return Err(e);
        }
    } else {
        println!(
            "Governor: Workspace for {} already exists. Resuming pulse.",
            task.id
        );
        // PRE-FLIGHT SYNC: Bring metadata and reflections back to root
        sync_status_from_workspace(&task, &path, &workspace_path)?;
        task = registry::read_task(&path)?;
    }

    // Transition to IN_PROGRESS in root registry
    task.status = TaskStatus::InProgress;
    registry::write_task(&path, &task)?;

    // Spawn Foreman Subagent
    println!("Governor: Spawning Foreman for {}", task.id);
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "foreman", None).await;

    // STATUS HAND-BACK
    sync_status_from_workspace(&task, &path, &workspace_path)?;

    // Reload task state after sync to see what the agent actually did
    let final_task = registry::read_task(&path)?;

    match result {
        Ok(_) => {
            if final_task.status == TaskStatus::InProgress {
                println!(
                    "Governor: Foreman for {} exited successfully but task remains IN_PROGRESS. Reverting to READY.",
                    task.id
                );
                let mut updated_task = final_task.clone();
                updated_task.status = TaskStatus::Ready;
                registry::write_task(&path, &updated_task)?;
            } else {
                println!(
                    "Governor: Foreman for {} finished pulse successfully (Status: {}).",
                    task.id, final_task.status
                );
                let mut updated_task = final_task.clone();
                if let Some(err) = updated_task.context.as_mut().and_then(|ctx| ctx.last_error.as_mut()) {
                    err.retry_count = 0;
                }
                registry::write_task(&path, &updated_task)?;
            }
            Ok(())
        }
        Err(e) => {
            println!("Governor: Foreman for {} failed: {}", task.id, e);
            let mut updated_task = registry::read_task(&path)?;
            let mut context = updated_task.context.clone().unwrap_or_default();
            let mut last_error = context.last_error.clone().unwrap_or_default();
            last_error.agent = "foreman".to_string();
            last_error.message = e.to_string();
            last_error.retry_count += 1;
            last_error.timestamp_secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
            
            let failure_count = last_error.retry_count;
            context.last_error = Some(last_error);
            updated_task.context = Some(context);

            if failure_count >= 3 {
                println!("Governor: Task {} failed {} times. Moving to STUCK.", task.id, failure_count);
                updated_task.status = TaskStatus::Stuck;
                let _ = generate_crisis_dashboard(&cwd, &workspace_path, &updated_task);
            } else {
                println!("Governor: Incrementing failure count for {} ({} failures). Reverting to READY.", task.id, failure_count);
                updated_task.status = TaskStatus::Ready;
            }
            registry::write_task(&path, &updated_task)?;
            Err(e)
        }
    }
}

async fn process_review_task(cwd: PathBuf, mut task: registry::Task, path: PathBuf) -> Result<()> {
    println!("Governor: Starting Quality Gate for Task {}", task.id);
    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    if !workspace_path.exists() {
        return Err(anyhow!("Workspace missing for review task {}", task.id));
    }

    sync_status_from_workspace(&task, &path, &workspace_path)?;
    task = registry::read_task(&path)?;

    println!("Governor: Spawning Chief for {}", task.id);
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "chief", None).await;

    sync_status_from_workspace(&task, &path, &workspace_path)?;

    match result {
        Ok(_) => {
            let mut updated_task = registry::read_task(&path)?;
            if let Some(err) = updated_task.context.as_mut().and_then(|ctx| ctx.last_error.as_mut()) {
                err.retry_count = 0;
            }
            registry::write_task(&path, &updated_task)?;
            Ok(())
        }
        Err(e) => {
            println!("Governor: Chief for {} failed: {}", task.id, e);
            Err(e)
        }
    }
}

fn sync_status_from_workspace(
    task: &registry::Task,
    root_path: &std::path::Path,
    workspace_path: &std::path::Path,
) -> anyhow::Result<()> {
    // 1. Sync Task JSON
    let workspace_registry_path = workspace_path
        .join("forge/registry/blueprints")
        .join(&task.blueprint)
        .join("tasks")
        .join(format!("{}.json", task.id));

    if workspace_registry_path.exists() {
        let workspace_task = registry::read_task(&workspace_registry_path)?;
        if workspace_task != *task {
            println!("Governor: Syncing task {} metadata from workspace", task.id);
            registry::write_task(root_path, &workspace_task)?;
        }
    }

    // 2. Sync Reflections
    let workspace_reflections_dir = workspace_path.join("forge/reflections");
    let root_reflections_dir = root_path.parent().and_then(|p| p.parent()).map(|p| p.join("forge/reflections")).unwrap_or_else(|| PathBuf::from("forge/reflections"));

    if workspace_reflections_dir.is_dir() {
        for entry in std::fs::read_dir(workspace_reflections_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("md") {
                let dest_path = root_reflections_dir.join(entry.file_name());
                if !dest_path.exists() {
                    println!("Governor: Syncing reflection {:?} to root.", entry.file_name());
                    std::fs::create_dir_all(&root_reflections_dir)?;
                    std::fs::copy(&path, &dest_path)?;
                }
            }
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
) -> Result<()> {
    let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe));
    let base_instruction = match recipe {
        "foreman" => format!("You are the Foreman for task {}. Coordinate the technical swarm.", task_id),
        "chief" => format!("You are the Chief for task {}. Perform the final Quality Gate.", task_id),
        "planner" => format!("You are the Planner for task {}. Analyze blockers.", task_id),
        _ => format!("Execute instructions for {} on task {}", recipe, task_id),
    };

    let instruction = if let Some(extra) = extra_instruction { format!("{}\n\n{}", base_instruction, extra) } else { base_instruction };
    let contract_header = format!("Task: {}\nWorkspace: {}\n\n", task_id, workspace_path.display());
    let full_instruction = format!("{}{}", contract_header, instruction);

    // Resolve the furnace executable path (relative to the current forge-cli exe)
    let furnace_exe_abs = if let Ok(mut exe) = std::env::current_exe() {
        exe.set_file_name("the-furnace");
        if exe.exists() {
            std::fs::canonicalize(exe).ok()
        } else {
            // Fallback for tests or unconventional installs: search in PATH
            Some(PathBuf::from("the-furnace"))
        }
    } else {
        Some(PathBuf::from("the-furnace"))
    };

    let extension_arg = if let Some(path) = furnace_exe_abs {
        format!("{} --stdio", path.to_string_lossy())
    } else {
        "the-furnace --stdio".to_string()
    };

    let log_path = workspace_path.join(format!("agent_{}_{}.log", recipe, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()));
    let log_file = std::fs::File::create(&log_path)?;

    let mut child = Command::new("goose")
        .arg("run")
        .arg("--recipe").arg(recipe_path)
        .arg("--with-extension").arg(extension_arg)
        .arg("--max-turns").arg("30")
        .arg("--max-tool-repetitions").arg("5")
        .arg("--no-session")
        .current_dir(workspace_path)
        .stdin(std::process::Stdio::piped())
        .stdout(log_file.try_clone()?)
        .stderr(log_file)
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(full_instruction.as_bytes())?;
    }

    let status = child.wait()?;
    if status.success() { Ok(()) } else { Err(anyhow!("{} subagent exited with status: {}", recipe, status)) }
}

fn generate_crisis_dashboard(
    _project_root: &Path,
    workspace_path: &Path,
    task: &registry::Task,
) -> anyhow::Result<PathBuf> {
    let dashboard_path = workspace_path.join("crisis_dashboard.md");
    let mut content = format!("# CRISIS DASHBOARD: TASK {}\n\n", task.id);
    let failure_count = task.context.as_ref().and_then(|c| c.last_error.as_ref()).map(|e| e.retry_count).unwrap_or(0);
    content.push_str(&format!("## Status: STUCK ({} failures)\n\n", failure_count));
    content.push_str(&format!("## Title: {}\n\n", task.title));
    content.push_str("## Dependency Analysis\n");
    content.push_str(&format!("- **Depends on:** {:?}\n", task.depends_on));
    content.push_str(&format!("- **Blocks:** {:?}\n\n", task.blocks));
    content.push_str("## Current Diff\n");
    if let Ok(output) = Command::new("git").arg("-C").arg(workspace_path).args(["diff", "HEAD"]).output() {
        content.push_str("```diff\n");
        content.push_str(&String::from_utf8_lossy(&output.stdout));
        content.push_str("\n```\n\n");
    }
    std::fs::write(&dashboard_path, content)?;
    Ok(dashboard_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use std::sync::Mutex;
    use tempfile::tempdir;

    static SERIAL_TEST: Mutex<()> = Mutex::new(());

    #[tokio::test]
    async fn test_governor_processes_ready_task() {
        let _guard = SERIAL_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_registry(&path);

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        mock_goose(&path, 0);
        pulse(path.clone()).await.unwrap();

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
    }

    #[tokio::test]
    async fn test_governor_stuck_after_three_failures() {
        let _guard = SERIAL_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_registry(&path);

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/B0001-T01.json");
        registry::write_task(&task_path, &task).unwrap();

        mock_goose(&path, 1);
        
        // 1st failure
        let _ = pulse(path.clone()).await;
        // 2nd failure
        let _ = pulse(path.clone()).await;
        // 3rd failure
        let _ = pulse(path.clone()).await;

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Stuck);
    }

    fn setup_basic_repo(path: &Path) {
        Command::new("git").arg("init").current_dir(path).output().unwrap();
        Command::new("git").arg("-C").arg(path).args(["config", "user.email", "test@example.com"]).output().unwrap();
        Command::new("git").arg("-C").arg(path).args(["config", "user.name", "Test User"]).output().unwrap();
        Command::new("git").arg("-C").arg(path).args(["commit", "--allow-empty", "-m", "initial commit"]).output().unwrap();
    }

    fn setup_registry(path: &Path) {
        let reg_dir = path.join("forge/registry");
        let b_dir = reg_dir.join("blueprints/B0001");
        fs::create_dir_all(b_dir.join("tasks")).unwrap();
        let manifest = r#"{"project": "Test", "version": "0.1.0", "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]}"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();
    }

    fn mock_goose(path: &Path, exit_code: i32) {
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        let furnace_path = bin_dir.join("the-furnace");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, format!("#!/bin/sh\nexit {}", exit_code)).unwrap();
            fs::write(&furnace_path, "#!/bin/sh\nexit 0").unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
            let mut f_perms = fs::metadata(&furnace_path).unwrap().permissions();
            f_perms.set_mode(0o755);
            fs::set_permissions(&furnace_path, f_perms).unwrap();
        }
        #[cfg(windows)]
        {
            fs::write(&goose_path.with_extension("bat"), format!("@exit /b {}", exit_code)).unwrap();
            fs::write(&furnace_path.with_extension("bat"), "@exit /b 0").unwrap();
        }
        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe { std::env::set_var("PATH", new_path); }
    }
}
