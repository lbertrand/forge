use anyhow::{Result, anyhow};
use forge_core::registry::{self, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::task::JoinSet;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Facility Governor Active (Implementation Phase)");

    // Configurable concurrency limit (could be moved to config.json later)
    let concurrency_limit = 1;

    // TODO: Implement persistent daemon loop with sleep/watcher
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    let mut ready_tasks = Vec::new();

    // 1. Discover READY tasks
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
                    if task.status == TaskStatus::Ready {
                        ready_tasks.push((task, path));
                    }
                }
            }
        }
    }

    if ready_tasks.is_empty() {
        println!("No READY tasks found. Facility IDLE.");
        return Ok(());
    }

    // Sort tasks by ID to ensure we take the earliest one first
    ready_tasks.sort_by(|a, b| a.0.id.cmp(&b.0.id));

    // 2. Process tasks in parallel up to concurrency limit
    let mut set = JoinSet::new();
    for (task, path) in ready_tasks.into_iter().take(concurrency_limit) {
        let cwd_clone = cwd.clone();
        set.spawn(async move { process_task(cwd_clone, task, path).await });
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

async fn process_task(cwd: PathBuf, mut task: registry::Task, path: PathBuf) -> Result<()> {
    println!("Governor: Starting Task {}", task.id);

    // Transition to IN_PROGRESS
    task.status = TaskStatus::InProgress;
    registry::write_task(&path, &task)?;

    // Create Workspace
    let workspace_manager = WorkspaceManager::new(&cwd);
    let workspace_path = cwd.join("forge/workspaces").join(&task.id);
    let branch_name = format!("task/{}", task.id);

    if let Err(e) = workspace_manager.add_worktree(&branch_name, &workspace_path) {
        println!(
            "Governor: Failed to create workspace for {}: {}",
            task.id, e
        );
        task.status = TaskStatus::Stuck;
        registry::write_task(&path, &task)?;
        return Err(e);
    }

    // Spawn Foreman Subagent
    println!("Governor: Spawning Foreman for {}", task.id);
    let result = spawn_foreman(&cwd, &workspace_path, &task.id).await;

    match result {
        Ok(_) => {
            println!("Governor: Foreman for {} finished successfully.", task.id);
            Ok(())
        }
        Err(e) => {
            println!("Governor: Foreman for {} failed: {}", task.id, e);
            task.status = TaskStatus::Stuck;
            registry::write_task(&path, &task)?;
            Err(e)
        }
    }
}

async fn spawn_foreman(project_root: &Path, workspace_path: &Path, task_id: &str) -> Result<()> {
    let recipe_path = project_root.join(".goose/recipes/foreman.yaml");
    let instruction = format!(
        "You are the Foreman for task {}. Execute the TDD pulse and verify compliance.",
        task_id
    );

    let contract_header = format!(
        "Task: {}\nWorkspace: {}\n\n",
        task_id,
        workspace_path.display()
    );
    let full_instruction = format!("{}{}", contract_header, instruction);

    let mut child = Command::new("goose")
        .arg("run")
        .arg("--recipe")
        .arg(recipe_path)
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
        Err(anyhow!("Foreman subagent exited with status: {}", status))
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
        let task_path = b_dir.join("tasks/T1.json");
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
        assert!(updated_task.status != TaskStatus::Ready);

        // 6. Verify worktree was created
        assert!(path.join("forge/workspaces").join(task_id).exists());

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }
}
