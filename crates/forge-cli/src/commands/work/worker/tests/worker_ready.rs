use super::*;

mod when_running_ready_task_lifecycles {
    use super::*;
    use crate::commands::work::worker::{
        MockExecutor, RealExecutor, WorkerResult, process_ready_task, process_ready_task_inner,
    };
    use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
    use tempfile::tempdir;

    async fn run_ready_task_basic() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S1").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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

        let ws_path = path.join(format!("forge/_runtime/workspaces/{global_id}"));
        let ws_task_dir = ws_path.join(format!(
            "forge/registry/specifications/{spec_id}/blueprints/{bp_id}/tasks"
        ));
        std::fs::create_dir_all(&ws_task_dir).unwrap();
        let mut ws_task = task.clone();
        ws_task.status = TaskStatus::Completed;
        std::fs::write(
            ws_task_dir.join(format!("{task_id}.md")),
            ws_task.to_markdown(),
        )
        .unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");
        let _res = process_ready_task_inner(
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
        .await
        .unwrap();

        verify_prompt_formatting(&path, &global_id, "foreman");
    }

    #[tokio::test]
    async fn should_process_ready_task_successfully_using_antigravity() {
        run_ready_task_basic().await;
    }

    #[tokio::test]
    async fn should_return_immediately_if_task_is_already_completed() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
    }

    #[tokio::test]
    async fn should_transition_to_dead_letter_on_logical_impossibility() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_mock_cli_provider(&path, 0);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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
        let ws_path = path.join(format!("forge/_runtime/workspaces/{global_id}"));
        std::fs::create_dir_all(&ws_path).unwrap();
        std::fs::write(ws_path.join("MOCK_LOGICALLY_IMPOSSIBLE"), "1").unwrap();

        let _ = std::process::Command::new("git")
            .current_dir(&path)
            .args(["add", "."])
            .output();
        let _ = std::process::Command::new("git")
            .current_dir(&path)
            .args(["commit", "-m", "clean"])
            .output();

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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);

        let final_task = registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn should_transition_to_stuck_on_failure_limit_reached() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S15").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
        let updated = registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Stuck);
    }
}

mod when_running_in_interactive_mode {
    use super::*;
    use crate::commands::work::worker::executor::{AgentProcess, SpawnConfig};
    use crate::commands::work::worker::{
        MockExecutor, WorkerResult, process_ready_task_inner, spawn_agent,
    };
    use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
    use std::time::Duration;
    use tempfile::tempdir;

    fn create_interactive_config<'a>(path: &'a std::path::Path) -> SpawnConfig<'a> {
        let mut config = SpawnConfig::new(path, path, "analyst");
        config.task_id = Some("T01");
        config.global_id = Some("S0016-B001-T01");
        config.specification_id = Some("S0016");
        config.blueprint_id = Some("B001");
        config.is_interactive = true;
        config.timeout_minutes = Some(1);
        config
    }

    #[tokio::test]
    async fn should_decline_processing_if_user_declines_spawn_prompt() {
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::UserDeclined);
        let ws_path = path.join(format!("forge/_runtime/workspaces/{global_id}"));
        assert!(
            !ws_path.exists(),
            "Worktree must not be created when user declines"
        );
    }

    #[tokio::test]
    async fn should_decline_processing_on_eof_input() {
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::UserDeclined);
        let ws_path = path.join(format!("forge/_runtime/workspaces/{global_id}"));
        assert!(
            !ws_path.exists(),
            "Worktree must not be created on EOF input"
        );
    }

    #[tokio::test]
    async fn should_create_worktree_only_after_user_confirms_spawn_prompt() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S15").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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

        let ws_path = path.join(format!("forge/_runtime/workspaces/{global_id}"));
        assert!(
            !ws_path.exists(),
            "Worktree must not exist before user prompt"
        );

        struct CreateWtExecutor {
            path: std::path::PathBuf,
            global_id: String,
        }

        impl crate::commands::work::worker::AgentExecutor for CreateWtExecutor {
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
        let executor = CreateWtExecutor {
            path: path.clone(),
            global_id: global_id.clone(),
        };

        let res = process_ready_task_inner(
            &executor,
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            tokio::sync::watch::channel(false).1,
            false,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
        assert!(
            ws_path.exists(),
            "Worktree must be created after user presses y"
        );
    }

    #[tokio::test]
    async fn should_bypass_silence_timeout_in_interactive_mode() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let mut config = create_interactive_config(path);
        config.silence_timeout_seconds = Some(1);

        let executor = MockExecutor::new(true).with_delay(Duration::from_secs(2));

        let (_tx, rx) = tokio::sync::watch::channel(false);
        let res = spawn_agent(&executor, config, rx).await;

        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn should_fail_when_interactive_process_exits_with_error() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let config = create_interactive_config(path);

        let executor = MockExecutor::new(false);

        let (_tx, rx) = tokio::sync::watch::channel(false);
        let res = spawn_agent(&executor, config, rx).await;

        let err_msg = res.unwrap_err().to_string();
        assert!(err_msg.contains("interactive session exited with status"));
    }

    #[tokio::test]
    async fn should_transition_to_review_on_successful_execution() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T05";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S15").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Review);
    }
}

mod when_handling_ready_task_errors {
    use super::*;
    use crate::commands::work::worker::{MockExecutor, WorkerResult, process_ready_task_inner};
    use forge_core::registry::{Task, TaskPulse, TaskStatus, write_task};
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_succeed_even_if_task_file_is_corrupted() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        fs::write(&spec_path, "# S1").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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
    async fn should_succeed_even_if_pulse_file_is_corrupted() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        fs::write(&spec_path, "# S1").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let runtime_dir = path.join(format!("forge/_runtime/tasks/{global_id}"));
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
    async fn should_handle_missing_parent_directories_gracefully() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "UNKNOWN";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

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
    async fn should_handle_root_level_paths_gracefully() {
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
    async fn should_reset_phase_to_implementation_on_dirty_worktree() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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
        let ws_path = path.join(format!("forge/_runtime/workspaces/{global_id}"));
        std::fs::create_dir_all(&ws_path).unwrap();

        // Make the worktree path read as a git work tree.
        crate::commands::work::tests::setup_test_repo(&ws_path);

        // Create an untracked/uncommitted file inside the worktree path to make it dirty
        std::fs::write(ws_path.join("dirty_file.rs"), "fn main() {}").unwrap();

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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);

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
            "Log should contain reset message, got: {messages:?}"
        );

        // Check that the pulse phase is indeed reset to Implementation
        let updated_pulse = TaskPulse::read(&path, &global_id).unwrap();
        assert_eq!(
            updated_pulse.context.unwrap().phase,
            forge_core::registry::PulsePhase::Implementation
        );
    }

    #[tokio::test]
    async fn should_recalculate_matrix_and_notify_reassigned_model_when_matrix_invalidated() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);
        setup_mock_cli(&path, "agy", 0);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S1").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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

        let runtime_dir = path.join("forge/_runtime");
        std::fs::create_dir_all(&runtime_dir).unwrap();
        // Ensure persona_matrix.json does NOT exist (invalidated)
        let matrix_path = runtime_dir.join("persona_matrix.json");
        if matrix_path.exists() {
            std::fs::remove_file(&matrix_path).unwrap();
        }

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"n\n"); // Decline spawn after prompt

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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::UserDeclined);

        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }

        let has_reassigned_notice = messages
            .iter()
            .any(|m| m.contains("Reassigned persona") || m.contains("reassigned"));
        assert!(
            has_reassigned_notice,
            "Expected reassignment notification, got: {messages:?}"
        );
    }

    #[tokio::test]
    async fn should_shutdown_without_prompt_when_all_quotas_exhausted_before_ready_spawn() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{spec_id}-{bp_id}-{task_id}");

        let spec_dir = path.join(format!("forge/registry/specifications/{spec_id}"));
        let b_dir = spec_dir.join(format!("blueprints/{bp_id}/tasks"));
        std::fs::create_dir_all(&b_dir).unwrap();

        let spec_path = spec_dir.join("specification.md");
        std::fs::write(&spec_path, "# S1").unwrap();

        let task_path = b_dir.join(format!("{task_id}.md"));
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

        let runtime_dir = path.join("forge/_runtime");
        std::fs::create_dir_all(&runtime_dir).unwrap();

        let cache = forge_core::pure::model_resolution::quota::QuotaCache::new(
            1787000000,
            vec![forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                category: "all-models".to_string(),
                limit_type: "Daily".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: Some("2026-10-22T04:00:00Z".to_string()),
            }],
        );
        cache.write_to_file(&runtime_dir).unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        // Empty reader: if it attempts to prompt, reader will return EOF and fail/decline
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Shutdown);

        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }

        let has_exhaustion_msg = messages.iter().any(|m| {
            m.contains("All model quota categories are exhausted")
                && m.contains("Earliest reset timestamp:")
        });
        assert!(
            has_exhaustion_msg,
            "Expected global quota exhaustion notice with reset timestamp, got: {messages:?}"
        );
    }
}
