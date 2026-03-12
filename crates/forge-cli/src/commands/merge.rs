use anyhow::{Result, anyhow};
use forge_core::registry::{self, Task, TaskStatus};
use forge_core::workspace::WorkspaceManager;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Command;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Integration Started (Merging approved tasks)");

    let main_branch = String::from_utf8_lossy(
        &Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()?
            .stdout,
    )
    .trim()
    .to_string();

    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    // 1. Collect all tasks
    let mut all_tasks = HashMap::new();
    let mut approved_tasks = Vec::new();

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
                    all_tasks.insert(task.id.clone(), (task.clone(), path));
                    if task.status == TaskStatus::Approved {
                        approved_tasks.push(task.id.clone());
                    }
                }
            }
        }
    }

    if approved_tasks.is_empty() {
        println!("No APPROVED tasks ready for merge.");
        return Ok(());
    }

    // 2. Sort approved tasks by dependencies (Simple topological sort subset)
    let mut sorted_tasks = Vec::new();
    let mut visited = HashSet::new();
    let mut processing = HashSet::new();

    fn visit(
        id: &str,
        all_tasks: &HashMap<String, (Task, PathBuf)>,
        approved_tasks: &Vec<String>,
        sorted_tasks: &mut Vec<String>,
        visited: &mut HashSet<String>,
        processing: &mut HashSet<String>,
    ) -> Result<()> {
        if processing.contains(id) {
            return Err(anyhow!("Dependency cycle detected involving {}", id));
        }
        if visited.contains(id) {
            return Ok(());
        }

        processing.insert(id.to_string());

        if let Some((task, _)) = all_tasks.get(id) {
            for dep_id in &task.depends_on {
                visit(
                    dep_id,
                    all_tasks,
                    approved_tasks,
                    sorted_tasks,
                    visited,
                    processing,
                )?;
            }
        }

        processing.remove(id);
        visited.insert(id.to_string());

        if approved_tasks.contains(&id.to_string()) {
            sorted_tasks.push(id.to_string());
        }
        Ok(())
    }

    for id in &approved_tasks {
        visit(
            id,
            &all_tasks,
            &approved_tasks,
            &mut sorted_tasks,
            &mut visited,
            &mut processing,
        )?;
    }

    for task_id in sorted_tasks {
        let (mut task, path) = all_tasks.get(&task_id).unwrap().clone();

        // RE-26: Registry Integrity Check
        let mut ready = true;
        for dep_id in &task.depends_on {
            if let Some((dep_task, _)) = all_tasks.get(dep_id) {
                if dep_task.status != TaskStatus::Completed
                    && dep_task.status != TaskStatus::Deprecated
                {
                    println!(
                        "Skipping {}: dependency {} is not COMPLETED (status: {})",
                        task_id, dep_id, dep_task.status
                    );
                    ready = false;
                    break;
                }
            } else {
                return Err(anyhow!(
                    "Task {} depends on missing task {}",
                    task_id,
                    dep_id
                ));
            }
        }

        if !ready {
            continue;
        }

        println!("Merging Task: {} - {}", task.id, task.title);

        let branch_name = format!("task/{}", task.id);

        // RE-27: Merge Commit with metadata
        let mut commit_msg = format!(
            "merge({}): {}\n\nRequirements satisfied:\n",
            task.id, task.title
        );
        for req in &task.ears_requirements {
            commit_msg.push_str(&format!("- {}\n", req));
        }

        let output = Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["merge", "--no-ff", "-m", &commit_msg, &branch_name])
            .output()?;

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stdout.contains("CONFLICT") || stderr.contains("CONFLICT") {
                println!(
                    "MERGE CONFLICT in {}. Halting for manual resolution.",
                    task_id
                );
                return Err(anyhow!(
                    "Merge conflict in {}: {}\n{}",
                    task_id,
                    stdout,
                    stderr
                ));
            }
            return Err(anyhow!(
                "Failed to merge task {}: {}\n{}",
                task_id,
                stdout,
                stderr
            ));
        }

        // Update status
        task.status = TaskStatus::Completed;
        registry::write_task(&path, &task)?;
        println!("Task {} integrated successfully.", task.id);

        // Delete the task branch
        let _ = Command::new("git")
            .arg("-C")
            .arg(&cwd)
            .args(["branch", "-D", &branch_name])
            .output();

        let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);

        // B0008-T03: The Archival Sweep (Must happen BEFORE pruning the worktree)
        let archive_base = cwd.join("forge/archives").join(&task.blueprint);
        std::fs::create_dir_all(&archive_base)?;

        // 1. Archive Audit Log (Read from the worktree's .runtime before it's deleted)
        let audit_log = workspace_path.join("forge/.runtime/audit/audit.log");
        if audit_log.exists() {
            let archive_audit_dir = archive_base.join("audit");
            std::fs::create_dir_all(&archive_audit_dir)?;
            let target_audit_log = archive_audit_dir.join("audit.log");
            if let Ok(content) = std::fs::read_to_string(&audit_log) {
                use std::io::Write;
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&target_audit_log)
                {
                    let _ = file.write_all(content.as_bytes());
                }
            }
        }

        // 2. Archive Crisis Dashboard (Generated by Governor in root)
        let crisis_dash = cwd
            .join("forge/.runtime/crisis")
            .join(format!("{}.md", task.id));
        if crisis_dash.exists() {
            let archive_crisis_dir = archive_base.join("crisis");
            std::fs::create_dir_all(&archive_crisis_dir)?;
            let _ = std::fs::rename(
                &crisis_dash,
                archive_crisis_dir.join(format!("{}.md", task.id)),
            );
        }

        // 3. Archive Post-Pulse Reflection (Tracked file, must use git mv)
        let reflection = cwd
            .join("forge/reflections")
            .join(format!("{}.md", task.id));
        if reflection.exists() {
            let archive_refl_dir = archive_base.join("reflections");
            std::fs::create_dir_all(&archive_refl_dir)?;
            let dest = archive_refl_dir.join(format!("{}.md", task.id));
            let _ = Command::new("git")
                .arg("-C")
                .arg(&cwd)
                .args(["mv", reflection.to_str().unwrap(), dest.to_str().unwrap()])
                .output();
        }

        // RE-29: Prune Worktree safely
        let workspace_manager = WorkspaceManager::new(&cwd);
        if workspace_path.exists() {
            println!("Pruning worktree for {}...", task.id);
            if let Err(e) = workspace_manager.prune_worktree_safe(&workspace_path, &main_branch) {
                println!("Warning: Failed to prune worktree for {}: {}", task.id, e);
            }
        }

        // Update all_tasks in memory for subsequent dependency checks
        if let Some(entry) = all_tasks.get_mut(&task_id) {
            entry.0.status = TaskStatus::Completed;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::{Task, TaskStatus};
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use tempfile::tempdir;

    fn setup_basic_repo(path: &Path) {
        Command::new("git")
            .arg("init")
            .current_dir(path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();
    }

    fn setup_manifest(path: &Path) {
        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        fs::create_dir_all(&registry_dir).unwrap();
        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest_json = serde_json::json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        });
        fs::write(&manifest_path, manifest_json.to_string()).unwrap();
    }

    #[test]
    fn test_merge_review_task() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Approved,
            ears_requirements: vec!["The system shall work.".to_string()],
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", &format!("task/{}", task_id)])
            .output()
            .unwrap();
        fs::write(path.join("feature.txt"), "feature data").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("add")
            .arg("feature.txt")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "feat"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();

        run(path.clone()).unwrap();

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Completed);
    }

    #[test]
    fn test_merge_prunes_worktree() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // Create worktree
        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        fs::create_dir_all(workspace_path.parent().unwrap()).unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", &format!("task/{}", task_id)])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "feat"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args([
                "worktree",
                "add",
                "-b",
                "dummy-branch",
                workspace_path.to_str().unwrap(),
                &format!("task/{}", task_id),
            ])
            .output()
            .unwrap();

        assert!(workspace_path.exists());

        run(path.clone()).unwrap();

        assert!(!workspace_path.exists());
    }

    #[test]
    fn test_merge_order_dependencies() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B0001".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        registry::write_task(&registry_dir.join("T1.json"), &t1).unwrap();
        registry::write_task(&registry_dir.join("T2.json"), &t2).unwrap();

        for tid in &["T1", "T2"] {
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["checkout", "-b", &format!("task/{}", tid)])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["commit", "--allow-empty", "-m", tid])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .arg("checkout")
                .arg("main")
                .output()
                .unwrap();
        }

        run(path.clone()).unwrap();

        let output = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["log", "--oneline"])
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&output.stdout);
        assert!(log.find("merge(T2)").unwrap() < log.find("merge(T1)").unwrap());
    }

    #[test]
    fn test_merge_cycle_detection() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec!["T2".to_string()],
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B0001".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        registry::write_task(&registry_dir.join("T1.json"), &t1).unwrap();
        registry::write_task(&registry_dir.join("T2.json"), &t2).unwrap();

        let result = run(path);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("cycle"));
    }

    #[test]
    fn test_merge_missing_dependency() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec!["MISSING".to_string()],
            ..Default::default()
        };
        registry::write_task(&registry_dir.join("T1.json"), &t1).unwrap();

        let result = run(path);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("missing task"));
    }

    #[test]
    fn test_merge_conflict() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        // Create conflict
        fs::write(path.join("conflict.txt"), "base").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("add")
            .arg("conflict.txt")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "base"])
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", "task/T1"])
            .output()
            .unwrap();
        fs::write(path.join("conflict.txt"), "t1").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("add")
            .arg("conflict.txt")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "feat t1"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();

        fs::write(path.join("conflict.txt"), "main").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("add")
            .arg("conflict.txt")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "main change"])
            .output()
            .unwrap();

        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        registry::write_task(&registry_dir.join("T1.json"), &t1).unwrap();

        let result = run(path);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("conflict"));
    }

    #[test]
    fn test_merge_dependency_not_completed() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            title: "T1".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            blueprint: "B0001".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Approved,
            depends_on: vec!["T1".to_string()],
            ..Default::default()
        };
        registry::write_task(&registry_dir.join("T1.json"), &t1).unwrap();
        registry::write_task(&registry_dir.join("T2.json"), &t2).unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", "task/T2"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "feat T2"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();

        run(path.clone()).unwrap();

        let updated_t2 = registry::read_task(&registry_dir.join("T2.json")).unwrap();
        assert_eq!(updated_t2.status, TaskStatus::Approved); // Should still be Approved, not Completed
    }

    #[test]
    fn test_merge_rev_parse_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        // No git repo initialized
        let result = run(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_merge_git_failure_not_conflict() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let task_id = "T1";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // We don't create the branch 'task/T1', so git merge task/T1 will fail with "not a commit"
        let result = run(path);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Failed to merge task")
        );
    }

    #[test]
    fn test_merge_conflict_manual_resolution() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        // Create conflict
        fs::write(path.join("file.txt"), "base").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["add", "file.txt"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "base"])
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", "task/T1"])
            .output()
            .unwrap();
        fs::write(path.join("file.txt"), "t1").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["add", "file.txt"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "t1"])
            .output()
            .unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();
        fs::write(path.join("file.txt"), "main").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["add", "file.txt"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "main"])
            .output()
            .unwrap();

        let registry_dir = path.join("forge/registry/blueprints/B0001/tasks");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B0001".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        registry::write_task(&registry_dir.join("T1.json"), &t1).unwrap();

        let result = run(path);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("conflict"));
    }

    #[test]
    fn test_merge_skips_blueprint_without_tasks_dir() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);

        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest_json = serde_json::json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": [{"id": "S1", "title": "S1", "file": "S1.md", "blueprint": "B0001"}]
        });
        fs::write(
            manifest_dir.join("manifest.json"),
            manifest_json.to_string(),
        )
        .unwrap();

        // Create blueprint dir but NO tasks dir
        fs::create_dir_all(path.join("forge/registry/blueprints/B0001")).unwrap();

        let result = run(path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_merge_prune_failure_warning() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // Create worktree
        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        fs::create_dir_all(&workspace_path).unwrap();

        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", &format!("task/{}", task_id)])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "feat"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();

        // Add worktree for real so pruning can fail if we mess with it
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args([
                "worktree",
                "add",
                workspace_path.to_str().unwrap(),
                &format!("task/{}", task_id),
            ])
            .output()
            .unwrap();

        // Create untracked file in worktree to force prune failure (RE-29)
        fs::write(workspace_path.join("untracked.txt"), "data").unwrap();

        run(path.clone()).unwrap();
        // Warning is printed, but merge succeeds.
    }

    #[test]
    fn test_merge_archives_artifacts() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_basic_repo(&path);
        setup_manifest(&path);

        let task_id = "B0001-T01";
        let task = Task {
            id: task_id.to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };
        let task_path = path.join("forge/registry/blueprints/B0001/tasks/T1.json");
        registry::write_task(&task_path, &task).unwrap();

        // Create task branch and merge it
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["checkout", "-b", &format!("task/{}", task_id)])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "feat"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .arg("checkout")
            .arg("main")
            .output()
            .unwrap();

        // Setup workspace with audit log
        let workspace_path = path.join("forge/.runtime/workspaces").join(task_id);
        let audit_dir = workspace_path.join("forge/.runtime/audit");
        fs::create_dir_all(&audit_dir).unwrap();
        fs::write(audit_dir.join("audit.log"), "test audit entry\n").unwrap();

        // Setup crisis dashboard
        let crisis_dir = path.join("forge/.runtime/crisis");
        fs::create_dir_all(&crisis_dir).unwrap();
        fs::write(crisis_dir.join(format!("{}.md", task_id)), "# Crisis").unwrap();

        // Setup reflection (tracked file)
        let refl_dir = path.join("forge/reflections");
        fs::create_dir_all(&refl_dir).unwrap();
        fs::write(refl_dir.join(format!("{}.md", task_id)), "# Reflection").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["add", "forge/reflections/"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "-m", "add reflection"])
            .output()
            .unwrap();

        run(path.clone()).unwrap();

        // Verify archives were created
        let archive_base = path.join("forge/archives/B0001");
        assert!(
            archive_base.join("audit/audit.log").exists(),
            "Audit log should be archived"
        );
        assert!(
            archive_base
                .join("crisis")
                .join(format!("{}.md", task_id))
                .exists(),
            "Crisis dashboard should be archived"
        );
        assert!(
            archive_base
                .join("reflections")
                .join(format!("{}.md", task_id))
                .exists(),
            "Reflection should be archived"
        );
    }
}
