use super::*;
use crate::commands::work::worker::executor::{AgentProcess, SpawnConfig};
use crate::commands::work::worker::{MockExecutor, WorkerResult, process_ready_task_inner};
use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_bdd_success_transition_to_review() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    // Initial state: Task is Ready in the pulse
    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    // Write task definition to disk (status will be read from pulse)
    write_task(&task_path, &task, None).unwrap();

    // Custom executor that updates pulse to REVIEW
    struct SuccessExecutor {
        path: std::path::PathBuf,
        global_id: String,
    }

    impl crate::commands::work::worker::AgentExecutor for SuccessExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            let mut pulse = TaskPulse::read(&self.path, &self.global_id).unwrap();
            let mut ctx = pulse.context.unwrap();
            ctx.status = Some(TaskStatus::Review);
            ctx.phase = forge_core::pure::task_machine::PulsePhase::Review;
            pulse.context = Some(ctx);
            pulse.write(&self.path, &self.global_id).unwrap();

            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(unsafe {
                std::mem::transmute::<i32, std::process::ExitStatus>(0i32)
            }));

            Ok(AgentProcess {
                stdout: Some(Box::new(tokio::io::BufReader::new(std::io::Cursor::new(
                    b"pulse COMPLETED",
                )))),
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let executor = SuccessExecutor {
        path: path.clone(),
        global_id: global_id.clone(),
    };

    let res = process_ready_task_inner(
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

    assert!(res.is_ok(), "Result error: {:?}", res.err());

    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Review);
}

#[tokio::test]
async fn test_bdd_failure_transition_to_stuck() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        failure_count: 0,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let executor = MockExecutor::new(false);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

    // FIRST ATTEMPT
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
        &executor,
        path.clone(),
        task.clone(),
        task_path.clone(),
        None,
        Some(spec_path.clone()),
        None,
        tx.clone(),
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok(), "res is err: {:?}", res.err());

    let pulse = TaskPulse::read(&path, &global_id).unwrap();
    assert_eq!(pulse.context.as_ref().unwrap().failure_count, 1);

    // SECOND ATTEMPT
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
        &executor,
        path.clone(),
        task.clone(),
        task_path.clone(),
        None,
        Some(spec_path.clone()),
        None,
        tx.clone(),
        reader,
        tokio::sync::watch::channel(false).1,
    )
    .await;
    assert!(res.is_ok());

    let pulse = TaskPulse::read(&path, &global_id).unwrap();
    assert_eq!(pulse.context.as_ref().unwrap().failure_count, 2);

    // THIRD ATTEMPT
    let reader = std::io::Cursor::new(b"y\n");
    let res = process_ready_task_inner(
        &executor,
        path.clone(),
        task.clone(),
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

    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::Stuck);
}

#[tokio::test]
async fn test_bdd_rework_escalation_to_dead_letter() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        rework_count: 5,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let executor = MockExecutor::new(true);

    let res = process_ready_task_inner(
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
    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::DeadLetter);
}

#[tokio::test]
async fn test_bdd_ready_end_of_input() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"");
    let executor = MockExecutor::new(true);

    let res = process_ready_task_inner(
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
    assert_eq!(res.unwrap(), WorkerResult::UserDeclined);
}

#[tokio::test]
async fn test_bdd_ready_shutdown_requested() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    struct ShutdownExecutor {
        tx: tokio::sync::watch::Sender<bool>,
    }

    impl crate::commands::work::worker::AgentExecutor for ShutdownExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            self.tx.send(true).unwrap();
            Err(anyhow::anyhow!("Shutdown requested by user"))
        }
    }

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let executor = ShutdownExecutor { tx: shutdown_tx };

    let res = process_ready_task_inner(
        &executor,
        path.clone(),
        task,
        task_path.clone(),
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        shutdown_rx,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Shutdown);
}

#[tokio::test]
async fn test_bdd_ready_next_role_none() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    let pulse = TaskPulse::default();
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");
    let executor = MockExecutor::new(true);

    let res = process_ready_task_inner(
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
}

#[tokio::test]
async fn test_bdd_ready_inspector_timeout() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Inspection,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    struct TimeoutExecutor {
        path: std::path::PathBuf,
        global_id: String,
    }

    impl crate::commands::work::worker::AgentExecutor for TimeoutExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            assert_eq!(config.timeout_minutes, Some(120));

            let mut pulse = TaskPulse::read(&self.path, &self.global_id).unwrap();
            let mut ctx = pulse.context.unwrap();
            ctx.phase = forge_core::pure::task_machine::PulsePhase::AuditPending;
            pulse.context = Some(ctx);
            pulse.write(&self.path, &self.global_id).unwrap();

            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(unsafe {
                std::mem::transmute::<i32, std::process::ExitStatus>(0i32)
            }));
            Ok(AgentProcess {
                stdout: Some(Box::new(tokio::io::BufReader::new(std::io::Cursor::new(
                    b"pulse COMPLETED",
                )))),
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let executor = TimeoutExecutor {
        path: path.clone(),
        global_id: global_id.clone(),
    };

    let res = process_ready_task_inner(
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
}

#[tokio::test]
async fn test_bdd_ready_review_phase_name() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T05";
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
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Review),
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reader = std::io::Cursor::new(b"y\n");

    struct ReviewExecutor {
        path: std::path::PathBuf,
        global_id: String,
    }
    impl crate::commands::work::worker::AgentExecutor for ReviewExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            let mut pulse = TaskPulse::read(&self.path, &self.global_id).unwrap();
            let mut ctx = pulse.context.unwrap();
            ctx.status = Some(TaskStatus::Approved);
            pulse.context = Some(ctx);
            pulse.write(&self.path, &self.global_id).unwrap();

            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(unsafe {
                std::mem::transmute::<i32, std::process::ExitStatus>(0i32)
            }));
            Ok(AgentProcess {
                stdout: Some(Box::new(tokio::io::BufReader::new(std::io::Cursor::new(
                    b"pulse COMPLETED",
                )))),
                stderr: None,
                exit_status: rx,
            })
        }
    }
    let executor = ReviewExecutor {
        path: path.clone(),
        global_id: global_id.clone(),
    };

    let res = process_ready_task_inner(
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

    let mut found_review_msg = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Review pulse START") {
            found_review_msg = true;
        }
    }
    assert!(found_review_msg);
}

#[tokio::test]
async fn test_bdd_ready_logical_impossibility() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T_IMPOSSIBLE";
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

    let mut pulse = TaskPulse::default();
    let context = forge_core::registry::pulse::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    };
    pulse.context = Some(context);
    pulse.write(&path, &global_id).unwrap();

    // Create a finding with LOGICALLY_IMPOSSIBLE verdict
    let findings_dir = path.join("forge/.runtime/tasks").join(&global_id);
    fs::create_dir_all(&findings_dir).unwrap();
    let findings_path = findings_dir.join("findings.log");
    let finding = serde_json::json!({
        "type": "VERDICT",
        "verdict": "LOGICALLY_IMPOSSIBLE",
        "details": "This task is impossible.",
        "agent": "smith",
        "ts": 123456789
    });
    fs::write(
        &findings_path,
        serde_json::to_string(&finding).unwrap() + "\n",
    )
    .unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    // Executor that doesn't change anything, logical impossibility is checked from findings.log
    let executor = MockExecutor::new(true);

    let res = process_ready_task_inner(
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
    let updated_task = registry::read_task(&task_path).unwrap();
    assert_eq!(updated_task.status, TaskStatus::DeadLetter);
}
