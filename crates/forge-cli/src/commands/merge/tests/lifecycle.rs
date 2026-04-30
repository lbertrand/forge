use super::*;

#[tokio::test]
async fn test_merge_rev_parse_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    // No git repo here
    let res = run(temp.path().to_path_buf());
    assert!(res.is_err());
}

#[tokio::test]
async fn test_merge_skips_blueprint_without_tasks_dir() {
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
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1");
    fs::create_dir_all(&b_dir).unwrap(); // No tasks/ subdir

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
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
}

#[tokio::test]
async fn test_merge_review_task() {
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
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    // T1: Review (Should NOT be merged)
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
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
    let _ = run(path.clone());

    let t1_up = forge_core::registry::read_task(&b_dir.join("T1.json")).unwrap();
    assert_eq!(t1_up.status, TaskStatus::Review);
}

#[tokio::test]
async fn test_merge_tasks_without_extension() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    fs::write(b_dir.join("T1"), "{}").unwrap(); // No extension

    let res = run(path);
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_merge_aborts_on_missing_manifest() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_git_repo(&path);
    // NO forge/registry/manifest.json
    let res = run(path);
    assert!(res.is_err());
}

#[tokio::test]
async fn test_merge_skips_directories_in_tasks_folder() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(b_dir.join("subdir")).unwrap(); // A directory where a file was expected

    let res = run(path);
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_merge_aborts_on_protected_branch() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_git_repo(&path);

    // We are on main branch by default.
    // Ensure we have a manifest.
    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    let res = run(path);
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_merge_git_failure_not_conflict() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    // Setup git repo but with invalid config to force fail
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("init")
        .output()
        .unwrap();
    // NO user config -> merge fails

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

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

    // Corrupt git definitively by removing the .git directory
    fs::remove_dir_all(path.join(".git")).unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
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
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Failed to merge task")
    );
}

#[tokio::test]
async fn test_merge_deprecated_dependency() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    // T1: Deprecated
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Deprecated,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    // T2: Verified, depends on T1
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t2);

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![
                    TaskEntry {
                        id: "T1".to_string(),
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T2".to_string(),
                        ..Default::default()
                    },
                ],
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

    // Create branch for T2
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .args(["-b", "task/S1-B1-T2"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "work"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .arg("main")
        .output()
        .unwrap();

    // Should succeed because T1 is Deprecated
    let res = run(path);
    assert!(res.is_ok());
}

#[tokio::test]
async fn test_merge_missing_dependency() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["MISSING".to_string()],
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    depends_on: vec!["MISSING".to_string()],
                    ..Default::default()
                }],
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

    let res = run(path);
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("depends on missing task")
    );
}

#[tokio::test]
async fn test_merge_idempotency() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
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

    // Simulate already merged by merging an empty commit
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .args(["-b", "task/S1-B1-T1"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "task work"])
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
        .args(["merge", "task/S1-B1-T1"])
        .output()
        .unwrap();

    // run should detect it's already integrated
    let _ = run(path.clone());
    let _ = run(path.clone());

    let t1_up = forge_core::registry::read_task(&b_dir.join("T1.json")).unwrap();
    assert_eq!(t1_up.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_merge_with_workspace_pruning() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let global_id = "S1-B1-T1";
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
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

    // Create a real git worktree to trigger pruning logic successfully
    let ws_dir = path.join("forge/.runtime/workspaces").join(global_id);
    // Prune expects the parent to exist
    fs::create_dir_all(ws_dir.parent().unwrap()).unwrap();

    // Create a branch for the worktree
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", &format!("worktree-{}", global_id)])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .arg("main")
        .output()
        .unwrap();

    let _ = Command::new("git")
        .arg("-C")
        .arg(&path)
        .args([
            "worktree",
            "add",
            ws_dir.to_str().unwrap(),
            &format!("worktree-{}", global_id),
        ])
        .output()
        .unwrap();

    // Create task branch with a commit (this is the branch we will merge)
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .args(["-b", &format!("task/{}", global_id)])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "work"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .arg("main")
        .output()
        .unwrap();

    let res = run(path.clone());
    assert!(res.is_ok());

    // Workspace should be pruned (deleted)
    assert!(!ws_dir.exists());
}

#[tokio::test]
async fn test_merge_critical_read_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                title: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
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

    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();
    fs::write(b_dir.join("T1.json"), "invalid json").unwrap();

    let res = run(path);
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Critical: Failed to read task")
    );
}

#[tokio::test]
async fn test_merge_archival_sweep_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();
    setup_git_repo(&path);

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    setup_task(&path, "S1", "B1", &t1);

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprints: vec![BlueprintEntry {
                id: "B1".to_string(),
                tasks: vec![TaskEntry {
                    id: "T1".to_string(),
                    ..Default::default()
                }],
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

    // Create a branch for the task
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T1"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["commit", "--allow-empty", "-m", "work"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .arg("checkout")
        .arg("main")
        .output()
        .unwrap();

    // To make archival sweep fail, create a file where the archive directory should be
    let archive_dir = path.join("forge/archives/S1-B1-T1");
    fs::create_dir_all(archive_dir.parent().unwrap()).unwrap();
    fs::write(&archive_dir, "not a dir").unwrap();

    let res = run(path);
    assert!(res.is_ok()); // run() logs a warning but continues
}
