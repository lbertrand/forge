use super::*;
use crate::commands::work::worker::{process_ready_task, process_review_task};
use forge_core::registry::{AgentRole, PulseContext, Task, TaskPulse};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_process_ready_task_max_agents() {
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

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // Setup workspace view with baton passed to Smith again (to keep loop going)
    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        1, // max_agents_per_pulse = 1
        false,
    )
    .await;
    assert!(res.is_ok());

    let mut found_max_threshold = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Max agent threshold reached") {
            found_max_threshold = true;
        }
    }
    assert!(found_max_threshold);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_escalation() {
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

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // Setup pulse state with high failure count to trigger Inspector
    let pulse_dir = path.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(PulseContext {
            failure_count: 3,
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join(format!("{}.json", global_id)),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        1,
        false,
    )
    .await;
    assert!(res.is_ok());

    let mut found_escalation = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Escalating to INSPECTOR") {
            found_escalation = true;
        }
    }
    assert!(found_escalation);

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

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&task).unwrap(),
    )
    .unwrap();

    // Trigger MOCK_LOGICALLY_IMPOSSIBLE
    fs::write(ws_path.join("MOCK_LOGICALLY_IMPOSSIBLE"), "").unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let res = process_review_task(
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        50,
        false,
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

    let updated_task: Task =
        serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    assert_eq!(updated_task.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_baton_fail() {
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

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    // Trigger MOCK_BATON_FAIL
    fs::write(ws_path.join("MOCK_BATON_FAIL"), "").unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    // Baton fail is handled internally
    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_remains_in_progress() {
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

    let task_path = b_dir.join(format!("{}.json", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();

    // Task remains IN_PROGRESS in workspace
    let mut ws_task = task.clone();
    ws_task.status = TaskStatus::InProgress;
    fs::write(
        ws_task_dir.join(format!("{}.json", task_id)),
        serde_json::to_string(&ws_task).unwrap(),
    )
    .unwrap();

    // Still pass baton in pulse context to see if it catches the IN_PROGRESS status
    let pulse_dir = path.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(PulseContext {
            assigned_role: Some(AgentRole::Foreman),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join(format!("{}.json", global_id)),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S1").unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let res = process_ready_task(
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        50,
        false,
    )
    .await;
    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_log_line_exhaustive() {
    let temp = tempdir().unwrap();
    let log_path = temp.path().join("test.log");
    let mut log_file = std::fs::File::create(&log_path).unwrap();
    let mut suppressing_error = false;

    // Test cases for log lines
    let cases = vec![
        ("", false, false), // Empty
        ("Normal line", false, false),
        ("Retrying with backoff... GaxiosError: timeout", true, true), // Triggers suppression
        ("  error detail", true, true),                                // Still suppressing
        ("}", true, true),
        ("]", true, true),
        ("{", true, true),
        ("[", true, true),
        ("\"", true, true),
        ("'", true, true),
        ("config: {}", true, true),
        ("response: {}", true, true),
        ("error: {}", true, true),
        ("status: 500", true, true),
        ("statusText: fail", true, true),
        ("request: {}", true, true),
        ("headers: {}", true, true),
        ("data: {}", true, true),
        ("Symbol(test)", true, true),
        ("retry: 1", true, true),
        ("New starting line", false, false), // Stops suppression
        ("YOLO MODE active", false, false),  // Filtered
        ("Cached credentials found", false, false), // Filtered
        ("Automatically approved", false, false), // Filtered
        ("jsonrpc request", false, false),   // Filtered
        ("executing tool: write_file", false, false), // Filtered
        ("● Tool called", false, false),     // Filtered
        ("pulse FINISHED", false, false),    // Filtered
        ("pulse COMPLETED", false, false),   // Filtered
        ("pulse FAILED", false, false),      // Filtered
        ("SomeFunction()", false, false),    // Filtered
    ];

    for (line, expect_suppressing, _expect_output) in cases {
        crate::commands::work::worker::spawner::process_log_line(
            line,
            &mut log_file,
            "TEST",
            "S1-B1-T1",
            &mut suppressing_error,
        );
        assert_eq!(
            suppressing_error, expect_suppressing,
            "Failed on line: {}",
            line
        );
    }
}

#[tokio::test]
async fn test_sync_status_complex_transitions() {
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let task_dir = path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&task_dir).unwrap();
    let task_path = task_dir.join(format!("{}.json", task_id));

    let initial_task = Task {
        id: task_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    fs::write(&task_path, serde_json::to_string(&initial_task).unwrap()).unwrap();

    let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
    let ws_task_dir = ws_path.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&ws_task_dir).unwrap();
    let ws_task_path = ws_task_dir.join(format!("{}.json", task_id));

    // Case 1: Pulse context PROPOSED -> Task status PROPOSED
    let ws_task = initial_task.clone();
    fs::write(&ws_task_path, serde_json::to_string(&ws_task).unwrap()).unwrap();

    let pulse_dir = ws_path.join("forge/.runtime/pulses");
    fs::create_dir_all(&pulse_dir).unwrap();
    let pulse = TaskPulse {
        context: Some(PulseContext {
            current_phase: "PROPOSED".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };
    fs::write(
        pulse_dir.join(format!("{}.json", global_id)),
        serde_json::to_string(&pulse).unwrap(),
    )
    .unwrap();

    crate::commands::work::worker::sync_status_from_workspace(
        &path,
        &ws_path,
        &task_path,
        &global_id,
        &initial_task,
    )
    .unwrap();

    let synced: Task = serde_json::from_str(&fs::read_to_string(&task_path).unwrap()).unwrap();
    assert_eq!(synced.status, TaskStatus::Proposed);
}
