use super::*;

pub mod ready_lifecycle {
    use super::*;
    use crate::commands::work::worker::{
        MockExecutor, WorkerResult, process_ready_task, process_ready_task_inner,
    };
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
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S1").unwrap();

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
        std::fs::create_dir_all(&ws_task_dir).unwrap();
        let mut ws_task = task.clone();
        ws_task.status = TaskStatus::Completed;
        std::fs::write(
            ws_task_dir.join(format!("{}.md", task_id)),
            ws_task.to_markdown(),
        )
        .unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");
        let res = process_ready_task_inner(
            &MockExecutor::new(true).with_stdout("pulse COMPLETED"),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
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

    #[tokio::test]
    async fn test_process_ready_task_completed_returns_immediately() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_mock_gemini(&path, 0);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let task_path = path.join("task.md");
        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0015".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let res = process_ready_task(
            &MockExecutor::new(true),
            path.clone(),
            task,
            task_path,
            tx,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
        assert_eq!(res.unwrap(), WorkerResult::Success);
    }

    #[tokio::test]
    async fn test_logical_impossibility_dead_letter() {
        use crate::commands::work::worker::RealExecutor;

        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        unsafe {
            std::env::set_var("FORGE_ROOT", &path);
        }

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
        std::fs::create_dir_all(&b_dir).unwrap();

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

        let mut pulse = TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::InspectionPending,
            status: Some(TaskStatus::Ready),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        // Injected mock flag file
        let ws_path = path.join(format!("forge/_runtime/workspaces/{}", global_id));
        std::fs::create_dir_all(&ws_path).unwrap();
        std::fs::write(ws_path.join("MOCK_LOGICALLY_IMPOSSIBLE"), "1").unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let res = process_ready_task_inner(
            &RealExecutor,
            path.clone(),
            task.clone(),
            task_path.clone(),
            task.specification.clone(),
            tx,
            std::io::Cursor::new(b"y\n"),
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;
        assert!(
            res.is_ok(),
            "Expected res to be Ok, but got Err: {:?}",
            res.err()
        );

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);

        unsafe {
            std::env::remove_var("FORGE_ROOT");
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_process_ready_task_failure_escalation_to_stuck() {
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
        write_task(&task_path, &task, None).unwrap();

        let mut pulse = TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(TaskStatus::Ready),
            failure_count: 3,
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path.clone(),
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
        let updated = registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Stuck);
    }
}

pub mod ready_interactive {
    use super::*;
    use crate::commands::work::worker::executor::{AgentProcess, SpawnConfig};
    use crate::commands::work::worker::{
        MockExecutor, WorkerResult, process_ready_task_inner, spawn_agent,
    };
    use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
    use std::time::Duration;
    use tempfile::tempdir;

    fn create_interactive_config<'a>(path: &'a std::path::Path) -> SpawnConfig<'a> {
        SpawnConfig {
            project_root: path,
            workspace_path: path,
            task_id: Some("T01"),
            global_id: Some("S0016-B001-T01"),
            specification_id: Some("S0016"),
            blueprint_id: Some("B001"),
            persona_name: "analyst",
            is_interactive: true,
            extra_instruction: None,
            timeout_minutes: Some(1),
        }
    }

    #[tokio::test]
    async fn test_process_ready_task_user_decline() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let global_id = "S0015-B001-T01";
        let pulse = TaskPulse {
            context: Some(registry::PulseContext {
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, global_id).unwrap();

        let task_path = path.join("task.md");
        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0015".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"n\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
        assert_eq!(res.unwrap(), WorkerResult::UserDeclined);
    }

    #[tokio::test]
    async fn test_process_ready_task_eof_input() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let global_id = "S0015-B001-T01";
        let pulse = TaskPulse {
            context: Some(registry::PulseContext {
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, global_id).unwrap();

        let task_path = path.join("task.md");
        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0015".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        // Empty input produces EOF
        let reader = std::io::Cursor::new(b"");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
        assert_eq!(res.unwrap(), WorkerResult::UserDeclined);
    }

    #[tokio::test]
    async fn test_spawn_agent_interactive_bypasses_timeout() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path();
        let config = create_interactive_config(path);

        let executor = MockExecutor::new(true).with_delay(Duration::from_secs(2));

        unsafe {
            std::env::set_var("FORGE_SILENCE_TIMEOUT_SECONDS", "1");
        }

        let (_tx, rx) = tokio::sync::watch::channel(false);
        let res = spawn_agent(&executor, config, rx).await;

        assert!(res.is_ok());

        unsafe {
            std::env::remove_var("FORGE_SILENCE_TIMEOUT_SECONDS");
        }
    }

    #[tokio::test]
    async fn test_spawn_agent_interactive_failure() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path();
        let config = create_interactive_config(path);

        let executor = MockExecutor::new(false);

        let (_tx, rx) = tokio::sync::watch::channel(false);
        let res = spawn_agent(&executor, config, rx).await;

        assert!(res.is_err());
        assert!(
            res.unwrap_err()
                .to_string()
                .contains("interactive session exited with status")
        );
    }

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

        let mut pulse = TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(TaskStatus::Ready),
            phase: forge_core::pure::task_machine::PulsePhase::Implementation,
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        write_task(&task_path, &task, None).unwrap();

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
                    pgid: None,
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
            task.clone(),
            task_path.clone(),
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Review);
    }
}

pub mod ready_errors {
    use super::*;
    use crate::commands::work::worker::{MockExecutor, WorkerResult, process_ready_task_inner};
    use forge_core::registry::{Task, TaskPulse, TaskStatus, write_task};
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_process_ready_task_corrupted_task_file() {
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

        let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
        let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
        fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        fs::write(&spec_path, "# S1").unwrap();

        let task_path = b_dir.join(format!("{}.md", task_id));
        fs::write(&task_path, "Invalid Task Content").unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(
            res.is_ok(),
            "Expected success even with corrupted task file, but got {:?}",
            res.err()
        );
    }

    #[tokio::test]
    async fn test_process_ready_task_corrupted_pulse_file() {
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
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let runtime_dir = path.join(format!("forge/_runtime/tasks/{}", global_id));
        fs::create_dir_all(&runtime_dir).unwrap();
        fs::write(runtime_dir.join("pulse.json"), "{ invalid json").unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(
            res.is_ok(),
            "Expected success even with corrupted pulse file, but got {:?}",
            res.err()
        );
    }

    #[tokio::test]
    async fn test_coverage_ready_path_parsing_none() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "UNKNOWN";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let task_path = path.join("task.md");
        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: "S0015".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let pulse = TaskPulse::default();
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"n\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn test_coverage_ready_path_parsing_no_parent() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let task_id = "T01";
        let bp_id = "B001";

        let spec_path = path.join("specification.md");
        fs::write(&spec_path, "# S15").unwrap();

        let task_path = path.join("task.md");
        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: "S0015".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"n\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn test_pre_flight_hygiene_check_resets_phase_on_dirty_worktree() {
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
        std::fs::create_dir_all(&b_dir).unwrap();

        let task_path = b_dir.join(format!("{}.md", task_id));
        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        // 1. Setup pulse with InspectionPending phase
        let mut pulse = TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            phase: forge_core::pure::task_machine::PulsePhase::InspectionPending,
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        // 2. Setup the workspace worktree path
        let ws_path = path.join(format!("forge/_runtime/workspaces/{}", global_id));
        std::fs::create_dir_all(&ws_path).unwrap();

        // Initialize a git repo inside the worktree path so it acts as inside a worktree
        let _ = std::process::Command::new("git")
            .arg("init")
            .current_dir(&ws_path)
            .output()
            .unwrap();

        // Create an untracked/uncommitted file inside the worktree path to make it dirty
        std::fs::write(ws_path.join("dirty_file.rs"), "fn main() {}").unwrap();

        // Force hygiene check in tests
        unsafe {
            std::env::set_var("FORGE_FORCE_HYGIENE_CHECK", "1");
        }

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"\n");

        let res = process_ready_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path.clone(),
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_FORCE_HYGIENE_CHECK");
        }

        assert!(res.is_ok());
        // It should have returned WorkerResult::Success because it reset the phase
        assert_eq!(res.unwrap(), WorkerResult::Success);

        // Check that a message was logged about resetting the phase
        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        let logged_reset = messages
            .iter()
            .any(|m| m.contains("Resetting phase to IMPLEMENTATION"));
        assert!(
            logged_reset,
            "Log should contain reset message, got: {:?}",
            messages
        );

        // Check that the pulse phase is indeed reset to Implementation
        let updated_pulse = TaskPulse::read(&path, &global_id).unwrap();
        assert_eq!(
            updated_pulse.context.unwrap().phase,
            forge_core::registry::PulsePhase::Implementation
        );
    }
}
