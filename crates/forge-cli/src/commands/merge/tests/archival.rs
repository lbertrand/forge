use super::*;

#[tokio::test]
async fn test_merge_archives_artifacts() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "init"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    // T1: Approved
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "-m", "add registry"])
        .output()
        .unwrap();

    // Create task branch
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T1"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // Create artifacts in centralized runtime directory
    let runtime_dir = path.join("forge/.runtime/tasks/S1-B1-T1");
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::write(runtime_dir.join("audit.log"), "log").unwrap();
    fs::write(runtime_dir.join("crisis.json"), "{}").unwrap();
    fs::write(runtime_dir.join("reflection.md"), "reflect").unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
                title: "B1".to_string(),
                tasks: vec![],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let _ = run(path.clone());

    // Verify archives
    let arch_dir = path.join("forge/archives/specifications/S1/blueprints/B1/tasks/T1");
    assert!(arch_dir.join("audit.log").exists());
    assert!(arch_dir.join("crisis.json").exists());
    assert!(arch_dir.join("reflection.md").exists());
    assert!(arch_dir.join("pulse.json").exists());

    // Verify they are committed
    let log = Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["log", "-n", "1", "--oneline"])
        .output()
        .unwrap();
    let log_str = String::from_utf8_lossy(&log.stdout);
    assert!(log_str.contains("archive task logs"));
}

#[tokio::test]
async fn test_merge_prunes_worktree() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "init"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let wt_path = path.join("forge/.runtime/workspaces/S1-B1-T1");
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args([
            "worktree",
            "add",
            "-b",
            "task/S1-B1-T1",
            wt_path.to_str().unwrap(),
            "main",
        ])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
                title: "B1".to_string(),
                tasks: vec![],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = run(path.clone());
    assert!(res.is_ok());

    // Verify worktree is pruned
    assert!(!wt_path.exists());
}

#[tokio::test]
async fn test_merge_prune_failure_warning() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "init"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let wt_path = path.join("forge/.runtime/workspaces/S1-B1-T1");
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args([
            "worktree",
            "add",
            "-b",
            "task/S1-B1-T1",
            wt_path.to_str().unwrap(),
            "main",
        ])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // Add untracked file to worktree to make prune_worktree_safe fail (Warning only)
    fs::write(wt_path.join("untracked.txt"), "noise").unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                status: Some(BlueprintStatus::Approved),
                title: "B1".to_string(),
                tasks: vec![],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = run(path.clone());
    assert!(res.is_ok()); // Should still be Ok, just a warning
}

#[tokio::test]
async fn test_archival_sweep_comprehensive() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path();

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(path, "S0001", "B1", &task);

    let runtime_dir = path.join("forge/.runtime/tasks/S0001-B1-T1");
    fs::write(runtime_dir.join("audit.log"), "audit log").unwrap();
    fs::write(runtime_dir.join("crisis.json"), "{}").unwrap();
    fs::write(runtime_dir.join("agent_smith.log"), "smith log").unwrap();
    fs::write(runtime_dir.join("agent_inspector.log"), "inspector log").unwrap();
    fs::write(runtime_dir.join("reflection.md"), "# Reflection").unwrap();

    let res = perform_archival_sweep(path, &task, "S0001-B1-T1");
    assert!(res.is_ok());

    let arch_dir = path.join("forge/archives/specifications/S0001/blueprints/B1/tasks/T1");
    assert!(arch_dir.join("audit.log").exists());
    assert!(arch_dir.join("pulse.json").exists());
    assert!(arch_dir.join("crisis.json").exists());
    assert!(arch_dir.join("agent_smith.log").exists());
    assert!(arch_dir.join("agent_inspector.log").exists());
    assert!(arch_dir.join("reflection.md").exists());
    assert!(!runtime_dir.exists());
}

#[test]
fn test_archival_sweep_invalid_id() {
    let temp = tempdir().unwrap();
    let path = temp.path();
    let task = Task::default();
    let res = perform_archival_sweep(path, &task, "INVALID");
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Invalid Global ID"));
}
