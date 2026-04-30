use super::*;
use forge_core::registry::{BlueprintEntry, SpecificationEntry, Task, TaskStatus};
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
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    setup_task(&path, "S1", "B1", &t1);
    setup_task(&path, "S1", "B1", &t2);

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

    // T1 and T2 should now be Completed
    let t1_up = forge_core::registry::read_task(&b_dir.join("T1.json")).unwrap();
    let t2_up = forge_core::registry::read_task(&b_dir.join("T2.json")).unwrap();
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
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    setup_task(&path, "S1", "B1", &t1);
    setup_task(&path, "S1", "B1", &t2);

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
                title: "B1".to_string(),
                tasks: vec![
                    TaskEntry {
                        id: "T1".to_string(),
                        status: TaskStatus::Pending,
                        ..Default::default()
                    },
                    TaskEntry {
                        id: "T2".to_string(),
                        status: TaskStatus::Approved,
                        depends_on: vec!["T1".to_string()],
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

    let res = run(path.clone());
    assert!(res.is_ok());

    // T2 should still be Approved (skipped)
    let t2_up = forge_core::registry::read_task(&b_dir.join("T2.json")).unwrap();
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

    // T1: Deprecated (terminal, not Completed)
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
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    setup_task(&path, "S1", "B1", &t1);
    setup_task(&path, "S1", "B1", &t2);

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

    let t2_up = forge_core::registry::read_task(&b_dir.join("T2.json")).unwrap();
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
        depends_on: vec!["MISSING".to_string()],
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
    // Missing dependency in same blueprint should be caught by write_task (validation)
    // but here we used setup_task which bypasses it.
    // The merge command should ideally catch it too.
    assert!(res.is_err());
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
        depends_on: vec!["T2".to_string()],
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    setup_task(&path, "S1", "B1", &t1);
    setup_task(&path, "S1", "B1", &t2);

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
    assert!(res.is_err());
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
        depends_on: vec!["T2".to_string()],
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    let mut all_tasks = HashMap::new();
    all_tasks.insert("S1-B1-T1".to_string(), (t1, b_dir.join("T1.json")));
    all_tasks.insert("S1-B1-T2".to_string(), (t2, b_dir.join("T2.json")));

    let approved = vec!["S1-B1-T1".to_string(), "S1-B1-T2".to_string()];
    let res = sort_approved_tasks(&approved, &all_tasks);
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .to_lowercase()
            .contains("cycle detected")
    );
}
