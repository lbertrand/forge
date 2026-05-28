use super::*;
use crate::commands::work::worker::{MockExecutor, WorkerResult, process_ready_task_inner};
use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
use tempfile::tempdir;

async fn run_ready_task_basic(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/_runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::Completed;
    fs::write(
        ws_task_dir.join(format!("{}.md", task_id)),
        ws_task.to_markdown(),
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res: anyhow::Result<WorkerResult> = process_ready_task_inner(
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

    verify_prompt_formatting(&path, &global_id, use_gemini, "foreman");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_basic_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_basic(true).await;
}

#[tokio::test]
async fn test_process_ready_task_basic_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_basic(false).await;
}

async fn run_logical_impossibility_dead_letter(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        phase: forge_core::pure::task_machine::PulsePhase::InspectionPending,
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };

    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/_runtime/workspaces/{}", global_id));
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

    // Simulate Agent writing LOGICALLY_IMPOSSIBLE to findings.log
    let runtime_task_dir = path.join(format!("forge/_runtime/tasks/{}", global_id));
    fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"smith","type":"VERDICT","verdict":"LOGICALLY_IMPOSSIBLE","details":"Impossible"}"#;
    fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let res: anyhow::Result<WorkerResult> = process_ready_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task,
        task_path.clone(),
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path),
        None,
        tx,
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    if let Err(ref e) = res {
        eprintln!("Error in process_ready_task: {}", e);
    }
    assert!(res.is_ok());

    verify_prompt_formatting(&path, &global_id, use_gemini, "foreman");

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_logical_impossibility_dead_letter(true).await;
}

#[tokio::test]
async fn test_logical_impossibility_dead_letter_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_logical_impossibility_dead_letter(false).await;
}

async fn run_ready_task_incomplete_bail(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/_runtime/workspaces/{}", global_id));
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

    // Mock CLI
    if use_gemini {
        setup_mock_gemini(&path, 0);
    } else {
        setup_mock_agy(&path, 0);
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\ny\ny\n");
    let res: anyhow::Result<WorkerResult> = process_ready_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
        path.clone(),
        task.clone(),
        task_path.clone(),
        Some(spec_dir.join(format!("blueprints/{}/blueprint.md", bp_id))),
        Some(spec_path.clone()),
        None,
        tx.clone(),
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    verify_prompt_formatting(&path, &global_id, use_gemini, "foreman");

    let mut found_bail = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("remained IN_PROGRESS") || msg.contains("baton was not passed") {
            found_bail = true;
        }
    }
    assert!(
        found_bail,
        "Did not find 'remained IN_PROGRESS' or 'baton was not passed' error in pulse messages"
    );

    unsafe {
        std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_incomplete_bail_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_incomplete_bail(true).await;
}

#[tokio::test]
async fn test_process_ready_task_incomplete_bail_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_incomplete_bail(false).await;
}

async fn run_ready_task_user_decline(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    // Status must be Pending for write_task
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set status via pulse
    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"n\n"); // Decline
    let res = process_ready_task_inner(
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
    assert_eq!(res.unwrap(), WorkerResult::UserDeclined);

    let mut found_decline_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("User declined to spawn") {
            found_decline_msg = true;
        }
    }
    assert!(found_decline_msg);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_user_decline_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_user_decline(true).await;
}

#[tokio::test]
async fn test_process_ready_task_user_decline_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_user_decline(false).await;
}

async fn run_ready_task_escalation(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Setup pulse state with high failure count to trigger Inspector
    let mut context = forge_core::registry::PulseContext {
        failure_count: 3,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Ready).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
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
    assert_eq!(res.unwrap(), WorkerResult::Success);

    let mut found_escalation = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Escalating to INSPECTOR") || msg.contains("Transitioning to STUCK") {
            found_escalation = true;
        }
    }
    assert!(found_escalation);

    let final_task = registry::read_task(&task_path.clone()).unwrap();
    assert_eq!(final_task.status, TaskStatus::Stuck);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_escalation_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_escalation(true).await;
}

#[tokio::test]
async fn test_process_ready_task_escalation_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_escalation(false).await;
}

async fn run_ready_task_assigned_role(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Setup pulse state with explicitly assigned phase
    let mut context = forge_core::registry::PulseContext {
        failure_count: 0,
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    };
    context.extra.insert(
        "status".to_string(),
        serde_json::to_value(TaskStatus::Ready).unwrap(),
    );
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, _) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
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

    verify_prompt_formatting(&path, &global_id, use_gemini, "smith");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_assigned_role_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_assigned_role(true).await;
}

#[tokio::test]
async fn test_process_ready_task_assigned_role_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_assigned_role(false).await;
}

async fn run_ready_task_stem_splitting(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set status via pulse
    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    // Use a spec path that doesn't end in 'specification.md' to trigger stem splitting
    let custom_spec_path = spec_dir.join("S0001_v1.md");
    fs::write(&custom_spec_path, "# S1").unwrap();

    let (tx, _) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
        &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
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
    assert!(res.is_ok());

    verify_prompt_formatting(&path, &global_id, use_gemini, "foreman");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_stem_splitting_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_stem_splitting(true).await;
}

#[tokio::test]
async fn test_process_ready_task_stem_splitting_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_stem_splitting(false).await;
}

async fn run_ready_task_baton_fail(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set status via pulse
    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let ws_path = path.join(format!("forge/_runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    // Trigger MOCK_BATON_FAIL
    fs::write(ws_path.join("MOCK_BATON_FAIL"), "").unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, _) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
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

    verify_prompt_formatting(&path, &global_id, use_gemini, "foreman");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_baton_fail_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_baton_fail(true).await;
}

#[tokio::test]
async fn test_process_ready_task_baton_fail_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_baton_fail(false).await;
}

async fn run_ready_task_remains_in_progress(use_gemini: bool) {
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
        status: TaskStatus::Ready,
        ..Default::default()
    };
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    write_task(&task_path, &task_for_disk, None).unwrap();

    // Set status via pulse
    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, _) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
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

    verify_prompt_formatting(&path, &global_id, use_gemini, "foreman");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_AGY_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_process_ready_task_remains_in_progress_gemini() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_remains_in_progress(true).await;
}

#[tokio::test]
async fn test_process_ready_task_remains_in_progress_agy() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    run_ready_task_remains_in_progress(false).await;
}
