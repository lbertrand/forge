use super::*;
use crate::commands::work::worker::{
    MockExecutor, WorkerResult, process_review_task, process_review_task_inner,
};
use forge_core::registry::{Task, TaskPulse, TaskStatus, write_task};
use tempfile::tempdir;

#[tokio::test]
async fn test_process_review_task_basic() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        status: Some(TaskStatus::Review),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_task_dir.join(format!("{}.md", task_id)),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res: anyhow::Result<WorkerResult> = process_review_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path,
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok(), "Result error: {:?}", res.err());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_baton_not_passed() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        status: Some(TaskStatus::Review),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    let ws_task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        title: "Test Task".to_string(),
        ears_requirements: vec!["Requirement 1".to_string()],
        ..Default::default()
    };
    fs::write(
        ws_task_dir.join(format!("{}.md", task_id)),
        ws_task.to_markdown(),
    )
    .unwrap();

    // Set trigger file for mock script to fail baton pass
    fs::write(ws_path.join("MOCK_BATON_FAIL"), "").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res: anyhow::Result<WorkerResult> = process_review_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path,
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("baton was not passed") {
            found_msg = true;
        }
    }
    assert!(
        found_msg,
        "Did not find 'baton was not passed' error in pulse messages"
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_logical_impossibility() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set phase via pulse
    let mut context = forge_core::registry::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Review).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    // Simulate Agent writing LOGICALLY_IMPOSSIBLE to findings.log
    let runtime_task_dir = path.join(format!("forge/.runtime/tasks/{}", global_id));
    fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"chief","type":"VERDICT","verdict":"LOGICALLY_IMPOSSIBLE","details":"Impossible"}"#;
    fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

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

    let mut found_logical_impossible = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Agent reported LOGICAL IMPOSSIBILITY") {
            found_logical_impossible = true;
        }
    }
    assert!(found_logical_impossible);

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_approval_path() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set phase to REVIEW
    let mut context = forge_core::registry::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Review).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    // Mock Chief transitions pulse to PROPOSED
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true).with_side_effect(|config| {
            let mut pulse = TaskPulse::read(config.project_root, config.global_id).unwrap();
            let mut context = pulse.context.unwrap();
            context.phase = forge_core::pure::task_machine::PulsePhase::Proposed;
            pulse.context = Some(context);
            pulse.write(config.project_root, config.global_id).unwrap();
        }),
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
    assert!(res.is_ok(), "Error: {:?}", res.err());

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Approved);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_rework_path() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let tempdir = tempdir().unwrap();
    let path = tempdir.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set phase to REVIEW
    let mut context = forge_core::registry::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Review).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    // Mock Chief transitions pulse to REWORK_REQUIRED
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_review_task_inner(
        &MockExecutor::new(true).with_side_effect(|config| {
            let mut pulse = TaskPulse::read(config.project_root, config.global_id).unwrap();
            let mut context = pulse.context.unwrap();
            context.phase = forge_core::pure::task_machine::PulsePhase::ReworkRequired;
            pulse.context = Some(context);
            pulse.write(config.project_root, config.global_id).unwrap();
        }),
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

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_user_declined_eof() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Review),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b""); // EOF immediately
    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        None,
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::UserDeclined);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_user_declined_explicit() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Review),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"n\n"); // Explicit decline
    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        None,
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::UserDeclined);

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

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Review),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // Trigger shutdown
    shutdown_tx.send(true).unwrap();

    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        None,
        None,
        tx,
        reader,
        shutdown_rx,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Shutdown);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_not_in_review() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Approved, // Not in Review
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Approved),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_review_task_inner(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        None,
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Success);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_role_defaulting() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let pulse = TaskPulse::default(); // No context
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_review_task_inner(
        &MockExecutor::new(true).with_side_effect(|config| {
            assert_eq!(config.persona_name, "foreman");
            let mut pulse = TaskPulse::read(config.project_root, config.global_id).unwrap();
            let context = forge_core::registry::pulse::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Proposed,
                ..Default::default()
            };
            pulse.context = Some(context);
            pulse.write(config.project_root, config.global_id).unwrap();
        }),
        path.clone(),
        task,
        task_path,
        None,
        None,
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
async fn test_process_review_task_spec_id_extraction() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join("forge/registry/specifications");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("S0001_v1.md"); // Non-standard name
    fs::write(&spec_path, "# S1").unwrap();

    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Review),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_review_task_inner(
        &MockExecutor::new(true).with_side_effect(|config| {
            assert_eq!(config.specification_id, "S0001");
            let mut pulse = TaskPulse::read(config.project_root, config.global_id).unwrap();
            let mut context = pulse.context.unwrap();
            context.phase = forge_core::pure::task_machine::PulsePhase::Proposed;
            pulse.context = Some(context);
            pulse.write(config.project_root, config.global_id).unwrap();
        }),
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

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_wrapper() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let _global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Approved, // Immediate return
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = process_review_task(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_other_roles() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set role to Inspector via pulse
    let mut context = forge_core::registry::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Inspection,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Review).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_review_task_inner(
        &MockExecutor::new(true).with_side_effect(|config| {
            // Should default to "chief" persona for non-Chief/Foreman roles in review.rs
            assert_eq!(config.persona_name, "chief");

            let mut pulse = TaskPulse::read(config.project_root, config.global_id).unwrap();
            let mut context = pulse.context.unwrap();
            context.phase = forge_core::pure::task_machine::PulsePhase::Proposed;
            pulse.context = Some(context);
            pulse.write(config.project_root, config.global_id).unwrap();
        }),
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

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_review_task_missing_context_after_spawn() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Create manifest to ensure status survives pulse deletion
    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest_content = serde_json::json!({
        "project": "Test Project",
        "version": "1.0.0",
        "specifications": [{
            "id": spec_id,
            "title": "Test Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "Test Blueprint",
                "tasks": [{
                    "id": task_id,
                    "title": "Test Task",
                    "status": "REVIEW"
                }]
            }]
        }]
    });
    fs::write(
        manifest_path,
        serde_json::to_string(&manifest_content).unwrap(),
    )
    .unwrap();

    let mut context = forge_core::registry::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Review).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_review_task_inner(
        &MockExecutor::new(true).with_side_effect(|config| {
            // Delete context
            let mut pulse = TaskPulse::read(config.project_root, config.global_id).unwrap();
            pulse.context = None;
            pulse.write(config.project_root, config.global_id).unwrap();
        }),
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

    let mut found_msg = false;
    while let Ok(msg) = rx.try_recv() {
        println!("DEBUG MSG: {}", msg);
        if msg.contains("baton was not passed") {
            found_msg = true;
        }
    }
    assert!(found_msg, "Did not find 'baton was not passed' in messages");

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    // Survives as Review because it's now in metadata
    assert_eq!(updated.status, TaskStatus::Review);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
