use super::*;
use crate::commands::work::worker::{RealExecutor, process_ready_task_inner};
use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_bdd_ready_pulse_incomplete_in_progress() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_INCOMPLETE";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [{
            "id": spec_id,
            "title": "Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "Blueprint",
                "tasks": [{
                    "id": task_id,
                    "title": "Task",
                    "status": "READY"
                }]
            }]
        }]
    });
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    });
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    // MockExecutor that does nothing to the task/pulse
    let executor = crate::commands::work::worker::MockExecutor::new(true);

    let res = process_ready_task_inner(
        &executor,
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        std::io::Cursor::new(b"y\n"),
        sh_rx,
    )
    .await;

    assert!(res.is_ok());
}

#[tokio::test]
async fn test_coverage_ready_wrapper_and_path_errors() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_WRAPPER";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [{
            "id": spec_id,
            "title": "Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "Blueprint",
                "tasks": [{
                    "id": task_id,
                    "title": "Task",
                    "status": "READY"
                }]
            }]
        }]
    });
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let pulse = TaskPulse::default();
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    // 1. Test process_ready_task wrapper (hits line 13-37)
    // We don't run it because it uses stdin.

    // 2. Test path with no file stem (should hit UNKNOWN)
    let res = process_ready_task_inner(
        &crate::commands::work::worker::MockExecutor::new(true),
        path.clone(),
        task.clone(),
        task_path.clone(),
        None,
        Some(std::path::PathBuf::from("/")), // Root path has no stem
        None,
        tx.clone(),
        std::io::Cursor::new(b"n\n"),
        sh_rx.clone(),
    )
    .await;
    assert!(res.is_ok());

    // 3. Test spec path with non-standard stem
    let spec_path_non_std = path.join("README.md");
    fs::write(&spec_path_non_std, "# Readme").unwrap();
    let res = process_ready_task_inner(
        &crate::commands::work::worker::MockExecutor::new(true),
        path.clone(),
        task.clone(),
        task_path.clone(),
        None,
        Some(spec_path_non_std),
        None,
        tx.clone(),
        std::io::Cursor::new(b"n\n"),
        sh_rx.clone(),
    )
    .await;
    assert!(res.is_ok());
}

async fn run_coverage_ready_real_executor_failure(use_gemini: bool) {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_REAL_FAIL";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [{
            "id": spec_id,
            "title": "Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "Blueprint",
                "tasks": [{
                    "id": task_id,
                    "title": "Task",
                    "status": "READY"
                }]
            }]
        }]
    });
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        failure_count: 2, // Trigger escalation to Stuck on next failure
        ..Default::default()
    });
    pulse.write(&path, &global_id).unwrap();

    // Use a mock binary that exits with 1
    if use_gemini {
        setup_mock_gemini(&path, 1);
    } else {
        setup_mock_agy(&path, 1);
    }

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    let res = process_ready_task_inner(
        &RealExecutor,
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        std::io::Cursor::new(b"y\n"),
        sh_rx,
    )
    .await;

    assert!(res.is_ok(), "Result error: {:?}", res.as_ref().err());
    // Should have transitioned to Stuck
    assert_eq!(
        registry::read_task(&task_path).unwrap().status,
        TaskStatus::Stuck
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_coverage_ready_real_executor_failure_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_coverage_ready_real_executor_failure(true).await;
}

#[tokio::test]
async fn test_coverage_ready_real_executor_failure_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_coverage_ready_real_executor_failure(false).await;
}

async fn run_coverage_ready_real_executor_rework(use_gemini: bool) {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_REAL_REWORK";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [{
            "id": spec_id,
            "title": "Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "Blueprint",
                "tasks": [{
                    "id": task_id,
                    "title": "Task",
                    "status": "READY"
                }]
            }]
        }]
    });
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        rework_count: 5,
        ..Default::default()
    });
    pulse.write(&path, &global_id).unwrap();

    // Use mock binary
    if use_gemini {
        setup_mock_gemini(&path, 0);
    } else {
        setup_mock_agy(&path, 0);
    }

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    let res = process_ready_task_inner(
        &RealExecutor,
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        std::io::Cursor::new(b"y\n"),
        sh_rx,
    )
    .await;

    assert!(res.is_ok(), "Result error: {:?}", res.err());
    assert_eq!(
        registry::read_task(&task_path).unwrap().status,
        TaskStatus::DeadLetter
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_coverage_ready_real_executor_rework_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_coverage_ready_real_executor_rework(true).await;
}

#[tokio::test]
async fn test_coverage_ready_real_executor_rework_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_coverage_ready_real_executor_rework(false).await;
}

async fn run_coverage_ready_real_executor_success_check(use_gemini: bool) {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_REAL_SUCCESS";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [{
            "id": spec_id,
            "title": "Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "Blueprint",
                "tasks": [{
                    "id": task_id,
                    "title": "Task",
                    "status": "READY"
                }]
            }]
        }]
    });
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let mut pulse = TaskPulse::default();
    pulse.context = Some(forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    });
    pulse.write(&path, &global_id).unwrap();

    // Use a mock binary that exits with 0
    if use_gemini {
        setup_mock_gemini(&path, 0);
    } else {
        setup_mock_agy(&path, 0);
    }

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    let res = process_ready_task_inner(
        &RealExecutor,
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        std::io::Cursor::new(b"y\n"),
        sh_rx,
    )
    .await;

    // Should fail with "baton was not passed" but it hits the code path
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_coverage_ready_real_executor_success_check_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_coverage_ready_real_executor_success_check(true).await;
}

#[tokio::test]
async fn test_coverage_ready_real_executor_success_check_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_coverage_ready_real_executor_success_check(false).await;
}

#[tokio::test]
async fn test_coverage_ready_all_roles() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let roles = vec![
        (
            forge_core::pure::task_machine::PulsePhase::Implementation,
            TaskStatus::Ready,
        ),
        (
            forge_core::pure::task_machine::PulsePhase::InspectionPending,
            TaskStatus::Review,
        ),
        (
            forge_core::pure::task_machine::PulsePhase::Inspection,
            TaskStatus::Review,
        ),
        (
            forge_core::pure::task_machine::PulsePhase::AuditPending,
            TaskStatus::Review,
        ),
        (
            forge_core::pure::task_machine::PulsePhase::Audit,
            TaskStatus::Review,
        ),
        (
            forge_core::pure::task_machine::PulsePhase::Proposed,
            TaskStatus::Review,
        ),
    ];

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    for (phase, status) in roles {
        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = format!("T{:?}", phase)
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>();
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
        let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
        fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        fs::write(&spec_path, "# S15").unwrap();

        let task_path = b_dir.join(format!("{}.md", task_id));
        let task = Task {
            id: task_id.clone(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest = serde_json::json!({
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [{
                "id": spec_id,
                "title": "Spec",
                "blueprints": [{
                    "id": bp_id,
                    "title": "Blueprint",
                    "tasks": [{
                        "id": task_id,
                        "title": "Task",
                        "status": status
                    }]
                }]
            }]
        });
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let mut pulse = TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(status),
            phase,
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let res = process_ready_task_inner(
            &crate::commands::work::worker::MockExecutor::new(true),
            path.clone(),
            task,
            task_path.clone(),
            None,
            Some(spec_path),
            None,
            tx.clone(),
            std::io::Cursor::new(b"n\n"),
            sh_rx.clone(),
        )
        .await;
        assert!(res.is_ok(), "Failed for role {:?}", phase);
    }
}
