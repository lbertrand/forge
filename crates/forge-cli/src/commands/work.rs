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

    // TODO: Implement persistent daemon loop with sleep/watcher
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
        if task.status == TaskStatus::Ready {
            ready_tasks.push((task.clone(), path.clone()));
        } else if task.status == TaskStatus::Review {
            review_tasks.push((task.clone(), path.clone()));
        }
    }

    if ready_tasks.is_empty() && review_tasks.is_empty() {
        println!("No READY or REVIEW tasks found. Facility IDLE.");
        return Ok(());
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

    Ok(())
}

async fn process_ready_task(cwd: PathBuf, mut task: registry::Task, path: PathBuf) -> Result<()> {
    println!("Governor: Starting Implementation for Task {}", task.id);

    // Transition to IN_PROGRESS in root registry
    task.status = TaskStatus::InProgress;
    registry::write_task(&path, &task)?;

    // Create Workspace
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
    }

    // Spawn Foreman Subagent
    println!("Governor: Spawning Foreman for {}", task.id);
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "foreman").await;

    // STATUS HAND-BACK
    sync_status_from_workspace(&task, &path, &workspace_path)?;

    match result {
        Ok(_) => {
            println!("Governor: Foreman for {} finished successfully.", task.id);
            Ok(())
        }
        Err(e) => {
            println!("Governor: Foreman for {} failed: {}", task.id, e);

            // Increment failure count
            let mut context = task.context.unwrap_or_default();
            context.failure_count += 1;
            task.context = Some(context.clone());

            if context.failure_count >= 3 {
                println!("Governor: Task {} reached failure threshold. Transitioning to STUCK.", task.id);
                task.status = TaskStatus::Stuck;
            } else {
                println!("Governor: Task {} failed {} times. Retrying.", task.id, context.failure_count);
                task.status = TaskStatus::Ready;
            }

            registry::write_task(&path, &task)?;
            Err(e)
        }
    }
}

async fn process_review_task(cwd: PathBuf, task: registry::Task, path: PathBuf) -> Result<()> {
    println!("Governor: Starting Quality Gate for Task {}", task.id);

    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    if !workspace_path.exists() {
        println!(
            "Governor: Error - Workspace for {} not found. Cannot run Quality Gate.",
            task.id
        );
        return Err(anyhow!("Workspace missing for review task {}", task.id));
    }

    // Spawn Chief Subagent
    println!("Governor: Spawning Chief for {}", task.id);
    let result = spawn_agent(&cwd, &workspace_path, &task.id, "chief").await;

    // STATUS HAND-BACK (Chief might move task to COMPLETED or back to READY/IN_PROGRESS for rework)
    sync_status_from_workspace(&task, &path, &workspace_path)?;

    match result {
        Ok(_) => {
            println!("Governor: Chief for {} finished successfully.", task.id);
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
) -> Result<()> {
    let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe));

    let instruction = match recipe {
        "foreman" => format!(
            "You are the Foreman for task {}. \
            Coordinate the technical swarm: \
            1. Spawn a 'smith' to implement. \
            2. Spawn 'inspector' and 'auditor' to verify. \
            3. Only move to REVIEW if ALL pass.",
            task_id
        ),
        "chief" => format!(
            "You are the Chief for task {}. \
            Perform the final Quality Gate: \
            1. Review the implementation, tests, and audit logs. \
            2. Prepare a Review Package for the Director. \
            3. If perfect, approve. If not, mandate REWORK.",
            task_id
        ),
        _ => format!("Execute instructions for {} on task {}", recipe, task_id),
    };

    let contract_header = format!(
        "Task: {}\nWorkspace: {}\n\n",
        task_id,
        workspace_path.display()
    );
    let full_instruction = format!("{}{}", contract_header, instruction);

    // Resolve the furnace executable path (relative to the current forge-cli exe)
    let extension_arg = if let Ok(mut furnace_exe) = std::env::current_exe() {
        furnace_exe.set_file_name("the-furnace");
        if let Ok(furnace_exe_abs) = std::fs::canonicalize(furnace_exe) {
            format!("{} --stdio", furnace_exe_abs.to_string_lossy())
        } else {
            "true".to_string() // Fallback for tests
        }
    } else {
        "true".to_string() // Fallback for tests
    };

    let mut child = Command::new("goose")
        .arg("run")
        .arg("--recipe")
        .arg(recipe_path)
        .arg("--with-extension")
        .arg(extension_arg)
        .arg("--no-session")
        .arg("--quiet")
        .current_dir(workspace_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(full_instruction.as_bytes())?;
    }

    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(anyhow!(
            "{} subagent exited with status: {}",
            recipe,
            status
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_governor_processes_ready_task() {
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

        // 5. Verify task status was updated
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::InProgress);

        // 6. Verify worktree was created
        assert!(path.join("forge/workspaces").join(task_id).exists());

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_stuck_after_three_failures() {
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
        assert_eq!(task.context.unwrap().failure_count, 1);

        // 5. Run Governor 2nd time
        let _ = run(path.clone()).await;
        task = registry::read_task(&task_path).unwrap();
        assert_eq!(task.status, TaskStatus::Ready);
        assert_eq!(task.context.unwrap().failure_count, 2);

        // 6. Run Governor 3rd time
        let _ = run(path.clone()).await;
        task = registry::read_task(&task_path).unwrap();
        assert_eq!(task.status, TaskStatus::Stuck);
        assert_eq!(task.context.unwrap().failure_count, 3);

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[tokio::test]
    async fn test_governor_promotes_pending_task() {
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
