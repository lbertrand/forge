use super::*;
use forge_core::registry::{SpecificationEntry, Task, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn setup_git_repo(path: &Path) {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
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
        .args(["config", "user.name", "Test"])
        .output()
        .unwrap();
    // commit-graph settings to avoid issues in some environments
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "commit.gpgsign", "false"])
        .output()
        .unwrap();
}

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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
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

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    // Create task branches
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/T1"])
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
        .args(["checkout", "-b", "task/T2"])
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
            blueprint: Some("B1".to_string()),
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
async fn test_merge_conflict() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);

    fs::write(path.join("file.txt"), "base").unwrap();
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
        .args(["commit", "-m", "init"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    // T1: Approved
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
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

    // Create conflict in task branch
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/T1"])
        .output()
        .unwrap();
    fs::write(path.join("file.txt"), "conflict").unwrap();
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
        .args(["commit", "-m", "task change"])
        .output()
        .unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();
    fs::write(path.join("file.txt"), "main change").unwrap();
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
        .args(["commit", "-m", "main change"])
        .output()
        .unwrap();

    fs::create_dir_all(&b_dir).unwrap();
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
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
    if let Err(ref e) = res {
        println!("DEBUG Error: {}", e);
    }
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .to_lowercase()
            .contains("conflict")
    );
}

#[tokio::test]
async fn test_merge_rev_parse_fail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    // No git repo here
    let res = run(temp.path().to_path_buf());
    assert!(res.is_err());
}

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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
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
        .args(["checkout", "-b", "task/T1"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();

    // Create artifacts in workspace
    let ws_dir = path.join("forge/.runtime/workspaces/T1/forge");
    fs::create_dir_all(&ws_dir).unwrap();
    fs::write(ws_dir.join("audit.log"), "log").unwrap();
    fs::create_dir_all(ws_dir.join(".runtime/crisis")).unwrap();
    fs::write(ws_dir.join(".runtime/crisis/dashboard.json"), "{}").unwrap();
    fs::write(ws_dir.join(".runtime/reflection.md"), "reflect").unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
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
    let arch_dir = path.join("forge/archives/B1/T1");
    assert!(arch_dir.join("audit.log").exists());
    assert!(arch_dir.join("crisis/dashboard.json").exists());
    assert!(arch_dir.join("reflection.md").exists());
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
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

    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "-b", "task/T2"])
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
            blueprint: Some("B1".to_string()),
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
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
        depends_on: vec!["T1".to_string()],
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
        .args(["checkout", "-b", "task/T2"])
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
            blueprint: Some("B1".to_string()),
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    // T2: Approved, depends on MISSING
    let t2 = Task {
        id: "T2".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        depends_on: vec!["MISSING".to_string()],
        ..Default::default()
    };
    fs::write(b_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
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
    assert!(res.unwrap_err().to_string().contains("missing task"));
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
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

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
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
        .args(["checkout", "-b", "task/T1"])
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
            blueprint: Some("B1".to_string()),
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();

    let wt_path = path.join("forge/.runtime/workspaces/T1");
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args([
            "worktree",
            "add",
            "-b",
            "task/T1",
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
            blueprint: Some("B1".to_string()),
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();

    let wt_path = path.join("forge/.runtime/workspaces/T1");
    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args([
            "worktree",
            "add",
            "-b",
            "task/T1",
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
            blueprint: Some("B1".to_string()),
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
    let b_dir = reg_dir.join("blueprints/B1");
    fs::create_dir_all(&b_dir).unwrap(); // No tasks/ subdir

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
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
async fn test_merge_conflict_manual_resolution() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().join("repo");
    fs::create_dir_all(&path).unwrap();

    setup_git_repo(&path);

    fs::write(path.join("file.txt"), "base").unwrap();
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
        .args(["commit", "-m", "init"])
        .output()
        .unwrap();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("blueprints/B1/tasks");
    fs::create_dir_all(&b_dir).unwrap();

    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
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
        .args(["checkout", "-b", "task/T1"])
        .output()
        .unwrap();
    fs::write(path.join("file.txt"), "conflict").unwrap();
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
        .args(["commit", "-m", "task change"])
        .output()
        .unwrap();

    Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["checkout", "main"])
        .output()
        .unwrap();
    fs::write(path.join("file.txt"), "main change").unwrap();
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
        .args(["commit", "-m", "main change"])
        .output()
        .unwrap();

    fs::create_dir_all(&b_dir).unwrap();
    let t1 = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Approved,
        ..Default::default()
    };
    fs::write(b_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();

    let manifest = registry::Manifest {
        project: "T".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B1".to_string()),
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
    // Current behavior returns conflict error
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
    let b_dir = reg_dir.join("blueprints/B1/tasks");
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
            blueprint: Some("B1".to_string()),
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
async fn test_merge_cycle_detection_logic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let reg_dir = path.join("forge/registry");
    fs::create_dir_all(&reg_dir).unwrap();
    let b_dir = reg_dir.join("blueprints/B1/tasks");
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
    all_tasks.insert("T1".to_string(), (t1, b_dir.join("T1.json")));
    all_tasks.insert("T2".to_string(), (t2, b_dir.join("T2.json")));

    let res = sort_approved_tasks(&["T1".to_string(), "T2".to_string()], &all_tasks);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("cycle"));
}
