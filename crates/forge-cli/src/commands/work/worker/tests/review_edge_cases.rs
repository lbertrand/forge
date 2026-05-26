use super::*;
use crate::commands::work::worker::executor::AgentProcess;
use crate::commands::work::worker::{
    AgentExecutor, MockExecutor, RealExecutor, SpawnConfig, WorkerResult, process_review_task,
    process_review_task_inner,
};
use anyhow::Result;
use forge_core::pure::task_machine::PulsePhase;
use forge_core::registry::{PulseContext, Task, TaskPulse, TaskStatus, write_task};
use tempfile::tempdir;

fn setup_test_task(
    path: &std::path::Path,
    spec_id: &str,
    bp_id: &str,
    task_id: &str,
) -> (Task, std::path::PathBuf, std::path::PathBuf, String) {
    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    // Initialize pulse with REVIEW status so read_task/get_task_status works correctly
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(path, &global_id).unwrap();

    (task, task_path, spec_path, global_id)
}

#[tokio::test]
async fn test_process_review_task_user_decline() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"n\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(matches!(res, Ok(WorkerResult::UserDeclined)));

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("User declined") {
            found_msg = true;
        }
    }
    assert!(found_msg);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_eof() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b""); // Immediate EOF

    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(matches!(res, Ok(WorkerResult::UserDeclined)));

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("End of input reached") {
            found_msg = true;
        }
    }
    assert!(found_msg);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_shutdown() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let (_shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // We'll use a MockExecutor that returns an error which looks like a shutdown
    let res = process_review_task_inner(
        &MockExecutor::with_error("Shutdown requested by user"),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        shutdown_rx,
    )
    .await;

    assert!(matches!(res, Ok(WorkerResult::Shutdown)));

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Pulse aborted by user") {
            found_msg = true;
        }
    }
    assert!(found_msg);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_stuck_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Set pulse with high failure count
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            failure_count: 3, // Protocol RE-45 threshold
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    // Also add a finding to verify it's propagated even on STUCK
    let runtime_task_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    std::fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"auditor","type":"VERDICT","verdict":"FAIL","details":"Stuck finding"}"#;
    std::fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    let updated = forge_core::registry::get_task_status(&task_path, &global_id);
    assert_eq!(updated, TaskStatus::Stuck);

    let mut found_stuck_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("STUCK") {
            found_stuck_msg = true;
        }
    }
    assert!(found_stuck_msg);

    // Verify finding was propagated
    let updated_pulse = TaskPulse::read(&path, &global_id).unwrap();
    let context = updated_pulse.context.as_ref().unwrap();
    let evidence = context.extra.get("evidence").unwrap().as_array().unwrap();
    assert!(!evidence.is_empty());
    assert!(evidence.iter().any(|e| e["details"] == "Stuck finding"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_dead_letter_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Set pulse
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    // Simulate Agent writing LOGICALLY_IMPOSSIBLE to findings.log
    let runtime_task_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    std::fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"chief","type":"VERDICT","verdict":"LOGICALLY_IMPOSSIBLE","details":"Impossible"}"#;
    std::fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    let updated = forge_core::registry::get_task_status(&task_path, &global_id);
    assert_eq!(updated, TaskStatus::DeadLetter);

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("DEAD-LETTER") {
            found_msg = true;
        }
    }
    assert!(found_msg);

    // Verify finding was propagated
    let updated_pulse = TaskPulse::read(&path, &global_id).unwrap();
    let context = updated_pulse.context.as_ref().unwrap();
    let evidence = context.extra.get("evidence").unwrap().as_array().unwrap();
    assert!(!evidence.is_empty());
    assert!(evidence.iter().any(|e| e["details"] == "Impossible"));

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_complex_findings_propagation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    // Simulate Agent writing multiple findings to findings.log
    let runtime_task_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    std::fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"inspector","type":"VERDICT","verdict":"FAIL","details":"Logic error"}
{"ts":1700000001,"agent":"auditor","type":"VERDICT","verdict":"FAIL","details":"Protocol violation"}
"#;
    std::fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    // Verify both findings were propagated
    let updated_pulse = TaskPulse::read(&path, &global_id).unwrap();
    let context = updated_pulse.context.as_ref().unwrap();
    let evidence = context.extra.get("evidence").unwrap().as_array().unwrap();
    assert_eq!(evidence.len(), 2);
    assert!(evidence.iter().any(|e| e["details"] == "Logic error"));
    assert!(
        evidence
            .iter()
            .any(|e| e["details"] == "Protocol violation")
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

async fn run_review_task_transition_to_proposed(use_gemini: bool) {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    if use_gemini {
        setup_mock_gemini(&path, 0);
    } else {
        setup_mock_agy(&path, 0);
    }
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &RealExecutor,
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    let updated = forge_core::registry::get_task_status(&task_path, &global_id);
    assert_eq!(updated, TaskStatus::Proposed);

    let updated_pulse = TaskPulse::read(&path, &global_id).unwrap();
    assert_eq!(updated_pulse.context.unwrap().phase, PulsePhase::Proposed);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_review_task_transition_to_proposed_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_review_task_transition_to_proposed(true).await;
}

#[tokio::test]
async fn test_process_review_task_transition_to_proposed_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_review_task_transition_to_proposed(false).await;
}

#[tokio::test]
async fn test_process_review_task_baton_pass() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Start as Foreman
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let reader = std::io::Cursor::new(b"y\ny\n"); // Two loops: Foreman, then whatever it transitions to

    let res = process_review_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_public_wrapper_proposed() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (mut task, task_path, spec_path, global_id) =
        setup_test_task(&path, "S0001", "B001", "T01");

    // Set status to Proposed so it returns Success immediately
    task.status = TaskStatus::Proposed;

    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Proposed,
            status: Some(TaskStatus::Proposed),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let (_shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let res = process_review_task(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        shutdown_rx,
    )
    .await;

    assert!(matches!(res, Ok(WorkerResult::Success)));
}

#[tokio::test]
async fn test_process_review_task_foreman_role() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0001", "B001", "T01");

    // Force role to Foreman by setting phase to Idle
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Idle, // Active role: Foreman
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    // Use an executor that passes the baton to Chief
    struct BatonPassExecutor {
        project_root: std::path::PathBuf,
        global_id: String,
    }
    impl AgentExecutor for BatonPassExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let mut pulse = TaskPulse::read(&self.project_root, &self.global_id)?;
            if let Some(ctx) = &mut pulse.context {
                ctx.phase = PulsePhase::Review; // Pass to Chief
            }
            pulse.write(&self.project_root, &self.global_id)?;

            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let res = process_review_task_inner(
        &BatonPassExecutor {
            project_root: path.clone(),
            global_id: global_id.clone(),
        },
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
}

#[tokio::test]
async fn test_process_review_task_spec_id_from_filename() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, _spec_path, _global_id) = setup_test_task(&path, "S123", "B001", "T01");

    // Use a spec path that doesn't end in specification.md
    let custom_spec_path = path.join("S123_something.md");
    std::fs::write(&custom_spec_path, "# S123").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"n\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(custom_spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(matches!(res, Ok(WorkerResult::UserDeclined)));
}

#[tokio::test]
async fn test_process_review_task_next_role_none() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0001", "B001", "T01");

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    // Custom MockExecutor that clears the pulse context
    struct ClearPulseExecutor {
        project_root: std::path::PathBuf,
        global_id: String,
    }

    impl AgentExecutor for ClearPulseExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let pulse = TaskPulse {
                context: None,
                ..Default::default()
            };
            pulse.write(&self.project_root, &self.global_id)?;

            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));

            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let res = process_review_task_inner(
        &ClearPulseExecutor {
            project_root: path.clone(),
            global_id: global_id.clone(),
        },
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
}

#[tokio::test]
async fn test_process_review_task_baton_pass_failure_bail() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Force role to Foreman
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::ReviewPending, // Active role: Foreman
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    // Use an executor that DOES NOT pass the baton
    struct NoBatonExecutor;
    impl AgentExecutor for NoBatonExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let res = process_review_task_inner(
        &NoBatonExecutor,
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    // This will be caught by handle_task_error and return Ok(WorkerResult::Success)
    assert!(res.is_ok());
    assert!(matches!(res.unwrap(), WorkerResult::Success));
}

#[tokio::test]
async fn test_process_review_task_shutdown_msg_coverage() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    // Executor that returns shutdown error
    let res = process_review_task_inner(
        &MockExecutor::with_error("Shutdown requested by user"),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(matches!(res, Ok(WorkerResult::Shutdown)));

    let mut found = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Pulse aborted by user") {
            found = true;
        }
    }
    assert!(found);
}

#[tokio::test]
async fn test_process_review_task_inspector_persona() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Force role to Inspector
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Inspection, // Active role: Inspector
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    // We need an executor that we can query for the persona used
    struct PersonaTrackingExecutor {
        persona: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    }
    impl AgentExecutor for PersonaTrackingExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let mut p = self.persona.lock().unwrap();
            *p = Some(config.persona_name.to_string());

            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let persona_tracker = std::sync::Arc::new(std::sync::Mutex::new(None));
    let executor = PersonaTrackingExecutor {
        persona: persona_tracker.clone(),
    };

    // We also need the agent to pass the baton or change status to avoid infinite loop or error
    // In this test, we'll just let it fail the "baton pass" check or succeed once.
    // If it fails baton pass, it will bail and return Success (via handle_task_error).

    let _ = process_review_task_inner(
        &executor,
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    let used_persona = persona_tracker.lock().unwrap();
    assert_eq!(used_persona.as_deref(), Some("inspector"));
}

#[tokio::test]
async fn test_process_review_task_full_loop() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Start with ReviewPending (Foreman)
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::ReviewPending,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    std::fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    // Provide 4 'y' inputs for 4 agents (Foreman, Chief)
    // Wait, the loop will run multiple times.
    // 1. Foreman (ReviewPending -> Review)
    // 2. Chief (Review -> Proposed)
    let reader = std::io::Cursor::new(b"y\ny\ny\ny\n");

    struct StateTransitionExecutor {
        project_root: std::path::PathBuf,
        global_id: String,
        task_path: std::path::PathBuf,
    }
    impl AgentExecutor for StateTransitionExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let mut pulse = TaskPulse::read(&self.project_root, &self.global_id)?;
            let mut task = forge_core::registry::read_task(&self.task_path)?;

            if let Some(ctx) = &mut pulse.context {
                match ctx.phase {
                    PulsePhase::ReviewPending => {
                        ctx.phase = PulsePhase::Review; // Foreman transitions to Chief phase
                    }
                    PulsePhase::Review => {
                        ctx.phase = PulsePhase::Proposed; // Chief transitions to Proposed
                        ctx.status = Some(TaskStatus::Proposed); // Update pulse status
                        task.status = TaskStatus::Proposed; // Chief transitions task status
                        write_task(&self.task_path, &task, None)?;
                    }
                    _ => {}
                }
            }
            pulse.write(&self.project_root, &self.global_id)?;

            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(windows)]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));
            Ok(AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let executor = StateTransitionExecutor {
        project_root: path.clone(),
        global_id: global_id.clone(),
        task_path: task_path.clone(),
    };

    let res = process_review_task_inner(
        &executor,
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    let final_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(final_task.status, TaskStatus::Proposed);

    let final_pulse = TaskPulse::read(&path, &global_id).unwrap();
    assert_eq!(final_pulse.context.unwrap().phase, PulsePhase::Proposed);
}

#[tokio::test]
async fn test_process_review_task_rework_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let (task, task_path, spec_path, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

    // Set pulse with high rework count
    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            rework_count: 5,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    let updated = forge_core::registry::get_task_status(&task_path, &global_id);
    assert_eq!(updated, TaskStatus::DeadLetter);

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("DEAD-LETTER") && msg.contains("Rework count reached") {
            found_msg = true;
        }
    }
    assert!(found_msg);
}
