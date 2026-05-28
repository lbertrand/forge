#![allow(clippy::permissions_set_readonly_false)]
use super::*;
use crate::commands::work::worker::executor::{
    AgentExecutor, AgentProcess, MockExecutor, SpawnConfig,
};
use crate::commands::work::worker::{WorkerResult, process_ready_task, process_ready_task_inner};
use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
use tempfile::tempdir;

#[tokio::test]
async fn test_process_ready_task_completed_returns_immediately() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let _global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Completed,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    let res = process_ready_task(
        &MockExecutor::new(true),
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        sh_rx,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Success);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_eof_input() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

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

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b""); // EOF

    let res = process_ready_task_inner(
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

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::UserDeclined);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_rework_escalation() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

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

    let mut context = forge_core::registry::PulseContext {
        rework_count: 5,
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

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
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
    assert_eq!(res.unwrap(), WorkerResult::Success);

    let final_task = registry::read_task(&task_path).unwrap();
    assert_eq!(final_task.status, TaskStatus::DeadLetter);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_try_process_ready_task_shutdown() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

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

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    struct ShutdownExecutor;
    impl crate::commands::work::worker::AgentExecutor for ShutdownExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            Err(anyhow::anyhow!("Shutdown requested by user"))
        }
    }

    let (_sh_tx, sh_rx) = tokio::sync::watch::channel(false);

    let res = process_ready_task_inner(
        &ShutdownExecutor,
        path.clone(),
        task,
        task_path,
        None,
        Some(spec_path),
        None,
        tx,
        reader,
        sh_rx,
    )
    .await;

    assert!(res.is_ok());
    assert_eq!(res.unwrap(), WorkerResult::Shutdown);
}

#[tokio::test]
async fn test_process_ready_task_review_phase() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Review),
        phase: forge_core::pure::task_machine::PulsePhase::Review,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    // Mock executor that transitions to APPROVED
    struct ReviewSuccessExecutor {
        path: std::path::PathBuf,
        global_id: String,
    }

    impl crate::commands::work::worker::AgentExecutor for ReviewSuccessExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            let mut pulse = TaskPulse::read(&self.path, &self.global_id).unwrap();
            let mut ctx = pulse.context.unwrap();
            ctx.status = Some(TaskStatus::Approved);
            ctx.phase = forge_core::pure::task_machine::PulsePhase::Proposed;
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

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let executor = ReviewSuccessExecutor {
        path: path.clone(),
        global_id: global_id.clone(),
    };

    let res = process_ready_task_inner(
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

    assert!(res.is_ok());

    let mut has_review_start = false;
    let mut has_review_finish = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Review pulse START") {
            has_review_start = true;
        }
        if msg.contains("Review pulse FINISHED") {
            has_review_finish = true;
        }
    }
    assert!(has_review_start);
    assert!(has_review_finish);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_incomplete_in_progress() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Ready),
        phase: forge_core::pure::task_machine::PulsePhase::Implementation,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    struct InProgressExecutor {
        path: std::path::PathBuf,
        global_id: String,
        task_path: std::path::PathBuf,
    }

    impl AgentExecutor for InProgressExecutor {
        async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
            let mut pulse = TaskPulse::read(&self.path, &self.global_id).unwrap();
            let mut ctx = pulse.context.unwrap();
            ctx.status = Some(TaskStatus::InProgress);
            ctx.phase = forge_core::pure::task_machine::PulsePhase::Implementation;
            pulse.context = Some(ctx);
            pulse.write(&self.path, &self.global_id).unwrap();

            let mut task = registry::read_task(&self.task_path).unwrap();
            task.status = TaskStatus::InProgress;
            write_task(&self.task_path, &task, None).unwrap();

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

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let executor = InProgressExecutor {
        path: path.clone(),
        global_id: global_id.clone(),
        task_path: task_path.clone(),
    };

    let res = process_ready_task_inner(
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

    assert!(res.is_ok());

    let mut found_incomplete = false;
    while let Ok(msg) = rx.try_recv() {
        if msg.contains("Task remained IN_PROGRESS after execution") {
            found_incomplete = true;
        }
    }
    // handle_task_error logs the error message to the tx channel as a Governor message
    assert!(found_incomplete);

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_roles_coverage() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));

    let roles_to_test = vec![
        forge_core::pure::task_machine::PulsePhase::Audit,
        forge_core::pure::task_machine::PulsePhase::Idle, // For Governor? Wait, Idle is Foreman. There is no Governor phase in PulsePhase!
        forge_core::pure::task_machine::PulsePhase::Implementation,
    ];

    for phase in roles_to_test {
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

        let context = forge_core::registry::PulseContext {
            status: Some(TaskStatus::Ready),
            phase,
            ..Default::default()
        };
        let pulse = TaskPulse {
            context: Some(context),
            ..Default::default()
        };
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task,
            task_path.clone(),
            None,
            Some(spec_path.clone()),
            None,
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
        )
        .await;

        assert!(res.is_ok());
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_proposed_status() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Proposed,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let context = forge_core::registry::PulseContext {
        status: Some(TaskStatus::Proposed),
        phase: forge_core::pure::task_machine::PulsePhase::Proposed,
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(&path, &global_id).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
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

    assert!(res.is_ok());

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_transition_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set rework_count = 5 to trigger transition_task on line 101
    let mut context = forge_core::registry::PulseContext {
        rework_count: 5,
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

    // Make pulse.json read-only so AtomicTransaction fails
    let pulse_path = path
        .join("forge/_runtime/tasks")
        .join(&global_id)
        .join("pulse.json");
    let mut perms = std::fs::metadata(&pulse_path).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&pulse_path, perms.clone()).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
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

    // It should bubble up the error from transition_task
    println!("RES = {:?}", res);
    assert!(res.is_err());

    // Restore permissions so tempdir can be deleted
    let mut perms = std::fs::metadata(&pulse_path).unwrap().permissions();
    perms.set_readonly(false);
    std::fs::set_permissions(&pulse_path, perms).unwrap();

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_failure_count_stuck() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Set failure_count = 3
    let mut context = forge_core::registry::PulseContext {
        failure_count: 3,
        rework_count: 0,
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

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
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

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}

#[tokio::test]
async fn test_process_ready_task_failure_count_stuck_error() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_git_repo(&path);
    setup_mock_gemini(&path, 0);
    setup_furnace_lock(&path);
    setup_agent_assets(&path);

    let spec_id = "S0015";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let spec_path = spec_dir.join("specification.md");
    std::fs::write(&spec_path, "# S15").unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status: TaskStatus::Ready,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    let mut context = forge_core::registry::PulseContext {
        failure_count: 3,
        rework_count: 0,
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

    // Make pulse.json read-only to trigger error on transition_task
    let pulse_path = path
        .join("forge/_runtime/tasks")
        .join(&global_id)
        .join("pulse.json");
    let mut perms = std::fs::metadata(&pulse_path).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&pulse_path, perms.clone()).unwrap();

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = std::io::Cursor::new(b"y\n");

    let res = process_ready_task_inner(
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

    assert!(res.is_err());

    let mut perms = std::fs::metadata(&pulse_path).unwrap().permissions();
    perms.set_readonly(false);
    std::fs::set_permissions(&pulse_path, perms).unwrap();

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
    }
}
