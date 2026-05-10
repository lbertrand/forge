use super::*;
use crate::commands::work::worker::{MockExecutor, TaskPulsePaths, handle_task_error};
use forge_core::registry::{Task, TaskPulse, TaskStatus};
use tempfile::tempdir;

#[tokio::test]
async fn test_handle_task_error_basic() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, task_for_disk.to_markdown()).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: Some(&root.join("blueprint.md")),
        specification_path: Some(&root.join("specification.md")),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res: anyhow::Result<()> = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("test"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Ready);
}

#[tokio::test]
async fn test_handle_task_error_dead_letter() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();

    setup_mock_gemini(root, 0);

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, task_for_disk.to_markdown()).unwrap();

    let failure_count = 2;
    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::PulseContext {
        failure_count,
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: Some(&root.join("blueprint.md")),
        specification_path: Some(&root.join("specification.md")),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res: anyhow::Result<()> = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("test"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::Stuck);
}

#[tokio::test]
async fn test_handle_task_error_transient_does_not_increment_failure_count() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, task_for_disk.to_markdown()).unwrap();

    // Set failure_count to 4 — one more real failure would trigger DEAD-LETTER
    let failure_count = 4;
    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::PulseContext {
        failure_count,
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: Some(&root.join("blueprint.md")),
        specification_path: Some(&root.join("specification.md")),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    // Zero backoff for test speed
    unsafe {
        std::env::set_var("FORGE_TRANSIENT_BACKOFF_SECS", "0");
    }

    // Transient rate limit error — should NOT increment failure_count or move to DEAD-LETTER
    let res: anyhow::Result<()> = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("rate limit exceeded: 429 Too Many Requests"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    unsafe {
        std::env::remove_var("FORGE_TRANSIENT_BACKOFF_SECS");
    }

    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("API limit or transient error reached")
    );

    // Task status should be unchanged (still InProgress) — transient error, no status change
    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::InProgress);

    // failure_count should still be 4 — not incremented
    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    assert_eq!(updated_pulse.context.unwrap().failure_count, 4);
}

#[tokio::test]
async fn test_handle_task_error_silence_timeout_is_transient() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    // Status must be Pending for write_task, then set via pulse
    let mut task_for_disk = task.clone();
    task_for_disk.status = TaskStatus::Pending;
    fs::write(&task_path, task_for_disk.to_markdown()).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(root, &global_id).unwrap();

    // Write initial pulse so it can be read back
    let pulse = TaskPulse::default();
    pulse.write(root, &global_id).unwrap();

    let ws_path = root.join(format!("forge/.runtime/workspaces/{}", global_id));
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: Some(&root.join("blueprint.md")),
        specification_path: Some(&root.join("specification.md")),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    unsafe {
        std::env::set_var("FORGE_TRANSIENT_BACKOFF_SECS", "0");
    }

    let res: anyhow::Result<()> = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("SMITH pulse failed: silence timeout (1200s) exceeded"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    unsafe {
        std::env::remove_var("FORGE_TRANSIENT_BACKOFF_SECS");
    }

    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("API limit or transient error reached")
    );

    // failure_count should be 0 — silence timeout is transient
    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    let failure_count = updated_pulse.context.map(|c| c.failure_count).unwrap_or(0);
    assert_eq!(failure_count, 0);
}

#[tokio::test]
async fn test_handle_task_error_econnreset_is_transient() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    let pulse = TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            status: Some(TaskStatus::InProgress),
            failure_count: 0,
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let ws_path = root.join("ws");
    fs::create_dir_all(&ws_path).unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: Some(&spec_path),
        vision_path: None,
        workspace_path: &ws_path,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    // ECONNRESET should be transient
    let error = anyhow::anyhow!("request failed, reason: read ECONNRESET");

    let res = handle_task_error(
        &MockExecutor::new(true),
        paths,
        error,
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_err());
    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    assert_eq!(updated_pulse.context.unwrap().failure_count, 0);
}

#[tokio::test]
async fn test_handle_task_error_propagates_findings() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    let pulse = TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();

    // Write a finding to findings.log
    let runtime_task_dir = root.join(format!("forge/.runtime/tasks/{}", global_id));
    fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"smith","type":"VERDICT","verdict":"FAIL","details":"Important finding"}"#;
    fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: Some(&spec_path),
        vision_path: None,
        workspace_path: &root.join("ws"),
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let _ = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("agent crashed"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    let evidence = updated_pulse
        .context
        .unwrap()
        .extra
        .get("evidence")
        .cloned();
    assert!(evidence.is_some());
    let arr = evidence.unwrap().as_array().unwrap().clone();
    assert!(arr.iter().any(|e| e["details"] == "Important finding"));
}

#[tokio::test]
async fn test_handle_task_error_stuck_escalation_full_coverage() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let root = temp.path();

    setup_mock_gemini(root, 0);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    let pulse = TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            status: Some(TaskStatus::InProgress),
            failure_count: 2, // Next failure will be 3 -> STUCK
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();

    // Create a crisis.json to cover line 114
    let runtime_task_dir = root.join(format!("forge/.runtime/tasks/{}", global_id));
    fs::create_dir_all(&runtime_task_dir).unwrap();
    fs::write(
        runtime_task_dir.join("crisis.json"),
        r#"{"reason":"Test crisis"}"#,
    )
    .unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: Some(&spec_path),
        vision_path: None,
        workspace_path: &root.join("ws"),
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("permanent failure"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Stuck);
}

#[tokio::test]
async fn test_handle_task_error_rework_dead_letter() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    let pulse = TaskPulse {
        context: Some(forge_core::registry::PulseContext {
            status: Some(TaskStatus::InProgress),
            rework_count: 5, // Reached threshold
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: Some(&spec_path),
        vision_path: None,
        workspace_path: &root.join("ws"),
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let res = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("permanent failure"),
        &tx,
        "smith",
        TaskStatus::Ready,
        tokio::sync::watch::channel(false).1,
    )
    .await;

    assert!(res.is_ok());
    let updated_task = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::DeadLetter);
}

#[tokio::test]
async fn test_is_transient_error_comprehensive() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let ws_path = root.join("ws");
    fs::create_dir_all(&ws_path).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_, shutdown_rx) = tokio::sync::watch::channel(false);

    let transient_strings = vec![
        "rate limit",
        "quota",
        "429",
        "gaxioserror",
        "terminalquotaerror",
        "quota_exhausted",
        "silence timeout",
        "hard timed out",
        "resource exhausted",
        "service unavailable",
        "503",
        "502",
        "econnreset",
    ];

    for s in transient_strings {
        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                status: Some(TaskStatus::InProgress),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(root, &global_id).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            blueprint_path: None,
            specification_path: Some(&spec_path),
            vision_path: None,
            workspace_path: &ws_path,
        };

        let res = handle_task_error(
            &MockExecutor::new(true),
            paths,
            anyhow::anyhow!("Error: {}", s),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx.clone(),
        )
        .await;

        assert!(res.is_err(), "Error containing '{}' should be transient", s);
    }
}

#[tokio::test]
async fn test_handle_task_error_appends_findings() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    // Pulse with EXISTING evidence
    let mut context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    context
        .extra
        .insert("evidence".to_string(), serde_json::json!(["old finding"]));

    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();

    // New finding in log
    let runtime_task_dir = root.join(format!("forge/.runtime/tasks/{}", global_id));
    fs::create_dir_all(&runtime_task_dir).unwrap();
    let findings_content = r#"{"ts":1700000000,"agent":"smith","type":"VERDICT","verdict":"FAIL","details":"New finding"}"#;
    fs::write(runtime_task_dir.join("findings.log"), findings_content).unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: Some(&spec_path),
        vision_path: None,
        workspace_path: root,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("agent crashed"),
        &tx,
        "smith",
        TaskStatus::InProgress,
        shutdown_rx,
    )
    .await
    .unwrap();

    let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
    let evidence = updated_pulse
        .context
        .unwrap()
        .extra
        .get("evidence")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();

    // Should contain BOTH old and new findings
    assert!(evidence.iter().any(|v| v.as_str() == Some("old finding")));
    assert!(
        evidence
            .iter()
            .any(|v| v.is_object() && v["details"] == "New finding")
    );
}

#[tokio::test]
async fn test_handle_task_error_connection_reset_is_transient() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T10";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let b_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();
    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        status: TaskStatus::InProgress,
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    let spec_dir = root.join("forge/registry/specifications/S0015");
    fs::create_dir_all(&spec_dir).unwrap();
    let spec_path = spec_dir.join("specification.md");
    fs::write(&spec_path, "# S0015").unwrap();

    let paths = TaskPulsePaths {
        cwd: root,
        task_id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: None,
        specification_path: Some(&spec_path),
        vision_path: None,
        workspace_path: root,
    };

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let res = handle_task_error(
        &MockExecutor::new(true),
        paths,
        anyhow::anyhow!("Connection reset by peer"),
        &tx,
        "smith",
        TaskStatus::Ready,
        shutdown_rx,
    )
    .await;

    assert!(res.is_err(), "Connection reset should be transient");
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("transient error reached")
    );
}
