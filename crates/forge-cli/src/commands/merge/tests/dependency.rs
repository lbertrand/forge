use super::*;
use std::collections::HashMap;

#[tokio::test]
async fn test_merge_order_dependencies() {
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

    // T1: Approved
    // T2: Approved, depends on T1
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T1".to_string()],
        ..Default::default()
    };

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    // Create task branches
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
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T2"])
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

    // Verify T1 and T2 are Completed
    let t1_up: Task =
        serde_json::from_str(&fs::read_to_string(b_dir.join("T1.json")).unwrap()).unwrap();
    let t2_up: Task =
        serde_json::from_str(&fs::read_to_string(b_dir.join("T2.json")).unwrap()).unwrap();
    assert_eq!(t1_up.status, TaskStatus::Completed);
    assert_eq!(t2_up.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_merge_dependency_not_completed() {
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

    // T1: Pending
    // T2: Approved, depends on T1
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T1".to_string()],
        ..Default::default()
    };

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T2"])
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

    // T2 should still be Approved (skipped)
    let t2_up: Task =
        serde_json::from_str(&fs::read_to_string(b_dir.join("T2.json")).unwrap()).unwrap();
    assert_eq!(t2_up.status, TaskStatus::Approved);
}

#[tokio::test]
async fn test_merge_deprecated_dependency() {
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

    // T1: Deprecated (Should be treated as satisfied dependency)
    // T2: Approved, depends on T1
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Deprecated,
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T1".to_string()],
        ..Default::default()
    };

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();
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
        .args(["commit", "-m", "add tasks"])
        .output()
        .unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/S1-B1-T2"])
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

    let t2_up: Task =
        serde_json::from_str(&fs::read_to_string(b_dir.join("T2.json")).unwrap()).unwrap();
    assert_eq!(t2_up.status, TaskStatus::Completed);
}

#[tokio::test]
async fn test_merge_missing_dependency() {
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

    // T2: Approved, depends on MISSING
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-MISSING".to_string()],
        ..Default::default()
    };
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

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
    assert!(res.is_err(), "Expected error but got Ok");
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("missing task"),
        "Error message did not contain 'missing task': {}",
        err_msg
    );
}

#[tokio::test]
async fn test_merge_cycle_detection() {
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

    // T1 depends on T2, T2 depends on T1
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T2".to_string()],
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T1".to_string()],
        ..Default::default()
    };

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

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
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("cycle"));
}

#[tokio::test]
async fn test_merge_cycle_detection_logic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("specifications/S1/blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    // T1 depends on T2, T2 depends on T1
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T2".to_string()],
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["S1-B1-T1".to_string()],
        ..Default::default()
    };

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    let mut all_tasks = HashMap::new();
    all_tasks.insert("S1-B1-T1".to_string(), (t1, b_dir.join("T1.json")));
    all_tasks.insert("S1-B1-T2".to_string(), (t2, b_dir.join("T2.json")));

    let res = sort_approved_tasks(
        &["S1-B1-T1".to_string(), "S1-B1-T2".to_string()],
        &all_tasks,
    );
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("cycle"));
}
