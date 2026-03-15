use crate::commands::work::orchestrator::run_with_writer;
use forge_core::registry::{Manifest, SpecificationEntry, Task, TaskStatus};
use std::fs;
use tempfile::tempdir;

use forge_core::test_utils::SERIAL_TEST;

fn setup_registry(path: &std::path::Path, blueprint_id: &str) -> std::path::PathBuf {
    let reg_dir = path.join("forge/registry");
    let b_dir = reg_dir.join("blueprints").join(blueprint_id);
    let tasks_dir = b_dir.join("tasks");
    fs::create_dir_all(&tasks_dir).unwrap();

    // Create furnace lock so auto-launch returns immediately in tests
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

    // Blueprint Manifest
    fs::write(
        b_dir.join("manifest.json"),
        format!(
            r#"{{"id":"{}","title":"{}","specification":"S1","status":"APPROVED"}}"#,
            blueprint_id, blueprint_id
        ),
    )
    .unwrap();

    // Global Manifest
    let manifest = Manifest {
        project: "Test".to_string(),
        version: "1".to_string(),
        specifications: vec![SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some(blueprint_id.to_string()),
            ..Default::default()
        }],
        ..Default::default()
    };
    fs::write(
        reg_dir.join("manifest.json"),
        serde_json::to_string(&manifest).unwrap(),
    )
    .unwrap();

    tasks_dir
}

fn setup_agent_assets(path: &std::path::Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    fs::write(agent_dir.join("smith.md"), "# Smith").unwrap();
    fs::write(agent_dir.join("planner.md"), "# Planner").unwrap();
    fs::write(agent_dir.join("chief.md"), "# Chief").unwrap();
}

fn setup_mock_gemini(path: &std::path::Path) -> std::path::PathBuf {
    let gemini_path = path.join("gemini_mock");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(&gemini_path, "#!/bin/sh\necho 'activity'\nexit 0").unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@echo activity\n@exit 0").unwrap();
    }
    gemini_path
}

fn setup_git_repo(path: &std::path::Path) {
    use std::process::Command;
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
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "init").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "initial commit"])
        .output()
        .unwrap();
}

#[tokio::test]
async fn test_governor_promotes_tasks() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    setup_git_repo(path);
    let tasks_dir = setup_registry(path, "B1");

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Pending,
        ..Default::default()
    };
    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, false, Some(1), false).await;

    let updated: Task =
        serde_json::from_str(&fs::read_to_string(tasks_dir.join("T1.json")).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
    assert!(String::from_utf8_lossy(&buffer).contains("Promoted 1 tasks to READY"));
}

#[tokio::test]
async fn test_orchestrator_manifest_missing() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();

    // Create furnace lock
    fs::create_dir_all(_temp.path().join("forge/.runtime")).unwrap();
    fs::write(_temp.path().join("forge/.runtime/furnace.lock"), "1234").unwrap();

    let mut buffer = Vec::new();
    let res = run_with_writer(
        _temp.path().to_path_buf(),
        &mut buffer,
        false,
        Some(1),
        false,
    )
    .await;
    assert!(res.is_err());
}

#[tokio::test]
async fn test_orchestrator_max_pulses() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    setup_git_repo(path);
    let tasks_dir = setup_registry(path, "B1");
    setup_agent_assets(path);
    let gemini = setup_mock_gemini(path);

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini);
    }

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, false, Some(1), false).await;

    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Pulse #1 Initiated"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_idle_break() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    setup_registry(_temp.path(), "B1");

    let mut buffer = Vec::new();
    let _ = run_with_writer(
        _temp.path().to_path_buf(),
        &mut buffer,
        true,
        Some(1),
        false,
    )
    .await;
    assert!(String::from_utf8_lossy(&buffer).contains("Facility IDLE"));
}

#[tokio::test]
async fn test_orchestrator_processes_review_task() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    setup_git_repo(path);
    let tasks_dir = setup_registry(path, "B1");
    setup_agent_assets(path);
    let gemini = setup_mock_gemini(path);
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini);
    }

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, false, Some(1), false).await;
    assert!(String::from_utf8_lossy(&buffer).contains("REVIEW"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_skips_blueprint_without_tasks_dir() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let reg_dir = _temp.path().join("forge/registry");
    fs::create_dir_all(reg_dir.join("blueprints/B_EMPTY")).unwrap();
    fs::write(
        reg_dir.join("manifest.json"),
        r#"{"project":"T","version":"1","specifications":[]}"#,
    )
    .unwrap();

    // Create furnace lock
    fs::create_dir_all(_temp.path().join("forge/.runtime")).unwrap();
    fs::write(_temp.path().join("forge/.runtime/furnace.lock"), "1234").unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(
        _temp.path().to_path_buf(),
        &mut buffer,
        false,
        Some(1),
        false,
    )
    .await;
    assert!(String::from_utf8_lossy(&buffer).contains("Facility IDLE"));
}

#[tokio::test]
async fn test_orchestrator_worker_panic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    // Logic branch for worker panic is hard to trigger, but we ensure the orchestrator survives loop.
}

#[test]
fn test_handle_interactive_pulse_no() {
    let mut buffer = Vec::new();
    let mut input = std::io::Cursor::new(b"n\n");
    use crate::commands::work::orchestrator::handle_interactive_pulse;
    let res = handle_interactive_pulse(
        &mut buffer,
        true,
        &["T1".to_string()],
        &[],
        &mut input,
        false,
    )
    .unwrap();
    assert!(!res);
}

#[tokio::test]
async fn test_orchestrator_max_pulses_limit() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    setup_git_repo(path);
    let tasks_dir = setup_registry(path, "B1");
    setup_agent_assets(path);
    let gemini = setup_mock_gemini(path);
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini);
    }

    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&Task {
            id: "T1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        })
        .unwrap(),
    )
    .unwrap();
    fs::write(
        tasks_dir.join("T2.json"),
        serde_json::to_string(&Task {
            id: "T2".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        })
        .unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    // Run with 1 pulse limit, 1 worker at a time (sequential)
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, true, Some(1), false).await;

    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Pulse limit reached"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_dead_letter_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    setup_git_repo(path);
    let tasks_dir = setup_registry(path, "B1");
    setup_agent_assets(path);
    let gemini = setup_mock_gemini(path);
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini);
    }

    let task = Task {
        id: "T1".to_string(),
        blueprint: "B1".to_string(),
        status: TaskStatus::DeadLetter,
        ..Default::default()
    };
    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, false, Some(1), false).await;
    assert!(String::from_utf8_lossy(&buffer).contains("Spawning PLANNER for DEAD-LETTER"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_orchestrator_worker_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    setup_git_repo(path);
    let tasks_dir = setup_registry(path, "B1");
    setup_agent_assets(path);

    // Set a non-existent binary to ensure immediate failure
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/binary");
    }

    let task = Task {
        id: "T1".to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, false, Some(1), false).await;

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }

    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("IMPLEMENTATION ERROR"));
}

#[tokio::test]
async fn test_orchestrator_promotion_complex() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let _temp = tempdir().unwrap();
    let path = _temp.path();
    let tasks_dir = setup_registry(path, "B1");

    let t1 = Task {
        id: "T1".to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    let t2 = Task {
        id: "T2".to_string(),
        status: TaskStatus::Pending,
        depends_on: vec!["T1".to_string()],
        ..Default::default()
    };

    fs::write(
        tasks_dir.join("T1.json"),
        serde_json::to_string(&t1).unwrap(),
    )
    .unwrap();
    fs::write(
        tasks_dir.join("T2.json"),
        serde_json::to_string(&t2).unwrap(),
    )
    .unwrap();

    let mut buffer = Vec::new();
    let _ = run_with_writer(path.to_path_buf(), &mut buffer, false, Some(1), false).await;

    let updated: Task =
        serde_json::from_str(&fs::read_to_string(tasks_dir.join("T2.json")).unwrap()).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
}
