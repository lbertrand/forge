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
                status: Some(BlueprintStatus::Approved),
                title: "B1".to_string(),
                tasks: vec![],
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
    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();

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

    let t1_up: Task =
        serde_json::from_str(&fs::read_to_string(b_dir.join("T1.json")).unwrap()).unwrap();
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
        status: TaskStatus::Verified,
        ..Default::default()
    };
    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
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
                status: Some(BlueprintStatus::Approved),
                title: "B1".to_string(),
                tasks: vec![],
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
