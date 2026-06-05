use super::*;

pub mod review_lifecycle {
    use super::*;
    use crate::commands::work::worker::{MockExecutor, process_review_task_inner};
    use forge_core::registry::{self, Task, TaskPulse, TaskStatus, write_task};
    use tempfile::tempdir;

    async fn run_review_task_basic(use_gemini: bool) {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
            status: TaskStatus::Review,
            ..Default::default()
        };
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
            serde_json::to_string(&ws_task).unwrap(),
        )
        .unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");
        let res = process_review_task_inner(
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

        verify_prompt_formatting(&path, &global_id, use_gemini, "chief");

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
            std::env::remove_var("FORGE_FORCE_CLI");
        }
    }

    #[tokio::test]
    async fn test_process_review_task_basic_gemini() {
        run_review_task_basic(true).await;
    }

    #[tokio::test]
    async fn test_process_review_task_basic_agy() {
        run_review_task_basic(false).await;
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

        let (task, task_path, _, global_id) = setup_test_task_review(&path, "S0015", "B001", "T10");

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.phase = forge_core::pure::task_machine::PulsePhase::ReviewPending;
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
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

        assert!(res.is_ok(), "Result error: {:?}", res.err());

        let mut found_msg = false;
        while let Ok(msg) = rx.try_recv() {
            if msg.contains("baton was not passed") {
                found_msg = true;
            }
        }
        assert!(
            found_msg,
            "Did not find 'baton was not passed' error in messages"
        );
    }

    #[tokio::test]
    async fn test_process_review_task_stuck_escalation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let (task, task_path, _, global_id) = setup_test_task_review(&path, "S0015", "B001", "T10");

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.failure_count = 3;
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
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

    #[tokio::test]
    async fn test_process_review_task_dead_letter_escalation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let (task, task_path, _, global_id) = setup_test_task_review(&path, "S0015", "B001", "T10");

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.rework_count = 5;
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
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
        assert_eq!(updated.status, TaskStatus::DeadLetter);
    }

    fn setup_test_task_review(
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

        let pulse = TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(path, &global_id).unwrap();

        (task, task_path, spec_path, global_id)
    }
}

pub mod review_interactive {
    use super::*;
    use crate::commands::work::worker::{
        AgentExecutor, MockExecutor, SpawnConfig, WorkerResult, executor::AgentProcess,
        process_review_task, process_review_task_inner,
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

        let (task, task_path, _, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"n\n");

        let res = process_review_task_inner(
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

        assert!(matches!(res, Ok(WorkerResult::UserDeclined)));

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

        let (task, task_path, _, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"");

        let res = process_review_task_inner(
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

        assert!(matches!(res, Ok(WorkerResult::UserDeclined)));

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

        let (task, task_path, _, _global_id) = setup_test_task(&path, "S0015", "B001", "T10");

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let (sh_tx, sh_rx) = tokio::sync::watch::channel(false);
        sh_tx.send(true).unwrap();

        let res = process_review_task_inner(
            &MockExecutor::new(true),
            path.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            sh_rx,
            false,
        )
        .await;

        assert!(matches!(res, Ok(WorkerResult::Shutdown)));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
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

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T10";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let (task, task_path, _, _) = setup_test_task(&path, spec_id, bp_id, task_id);

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.phase = PulsePhase::ReviewPending; // Foreman is active
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        struct TransitionExecutor {
            path: std::path::PathBuf,
            global_id: String,
        }
        impl AgentExecutor for TransitionExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                let mut pulse = TaskPulse::read(&self.path, &self.global_id).unwrap();
                let mut ctx = pulse.context.unwrap();
                ctx.phase = PulsePhase::Proposed; // Exit loop
                pulse.context = Some(ctx);
                pulse.write(&self.path, &self.global_id).unwrap();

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
                    pgid: None,
                })
            }
        }

        let res = process_review_task_inner(
            &TransitionExecutor {
                path: path.clone(),
                global_id: global_id.clone(),
            },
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

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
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

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T10";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let (task, task_path, _, _) = setup_test_task(&path, spec_id, bp_id, task_id);

        // Dynamic persona resolution is tested using process_ready_task_inner since Inspection phase runs under InProgress status.
        let mut task = task;
        task.status = TaskStatus::InProgress;
        write_task(&task_path, &task, None).unwrap();

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.phase = PulsePhase::Inspection; // Inspector is active
        context.status = Some(TaskStatus::InProgress);
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        struct PersonaTrackingExecutor {
            task_path: std::path::PathBuf,
            persona: std::sync::Arc<std::sync::Mutex<Option<String>>>,
        }
        impl AgentExecutor for PersonaTrackingExecutor {
            async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
                let mut p = self.persona.lock().unwrap();
                *p = Some(config.persona_name.to_string());

                // Mark task as Completed to exit the loop
                let mut task = forge_core::registry::read_task(&self.task_path)?;
                task.status = TaskStatus::Completed;
                write_task(&self.task_path, &task, None)?;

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
                    pgid: None,
                })
            }
        }

        let persona_tracker = std::sync::Arc::new(std::sync::Mutex::new(None));
        let executor = PersonaTrackingExecutor {
            task_path: task_path.clone(),
            persona: persona_tracker.clone(),
        };

        let res = crate::commands::work::worker::process_ready_task_inner(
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
        .await;

        assert!(res.is_ok(), "res is Err: {:?}", res.err());

        let used_persona = persona_tracker.lock().unwrap();
        assert_eq!(used_persona.as_deref(), Some("inspector"));

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_process_review_task_phase_reconciliation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_mock_gemini(&path, 0);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T10";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let (task, task_path, _, _) = setup_test_task(&path, spec_id, bp_id, task_id);

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.phase = PulsePhase::Implementation; // Smith is active, but task is REVIEW (Inconsistent)
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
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

        // Should return SoftFailure because reconciliation worked (phase moved to ReviewPending),
        // then it tried to run the task, but the mock didn't pass the baton.
        assert!(res.is_ok(), "res is Err: {:?}", res.err());
        assert_eq!(res.unwrap(), WorkerResult::SoftFailure);

        // Verify phase was repaired
        let repaired_pulse = TaskPulse::read(&path, &global_id).unwrap();
        assert_eq!(
            repaired_pulse.context.unwrap().phase,
            PulsePhase::ReviewPending
        );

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

        let spec_id = "S0015";
        let bp_id = "B001";
        let task_id = "T10";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let (task, task_path, _, _) = setup_test_task(&path, spec_id, bp_id, task_id);

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.phase = PulsePhase::Proposed;
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

        let res = process_review_task(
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

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }
}

pub mod review_errors {
    use super::*;
    use crate::commands::work::worker::{MockExecutor, process_review_task_inner};
    use forge_core::pure::task_machine::PulsePhase;
    use forge_core::registry::{self, PulseContext, Task, TaskPulse, TaskStatus, write_task};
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
    async fn test_process_review_task_spec_id_from_filename() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_mock_gemini(&path, 0);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        // No parent path for specification, will derive from specification_id passed directly
        let task_path = path.join("T10.md");
        let task = Task {
            id: "T10".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0015".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let global_id = "S0015-B001-T10";
        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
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

        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_process_review_task_rework_escalation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let (task, task_path, _, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

        let mut pulse = TaskPulse::read(&path, &global_id).unwrap();
        let mut context = pulse.context.unwrap();
        context.rework_count = 5; // Triggers dead letter escalation immediately
        pulse.context = Some(context);
        pulse.write(&path, &global_id).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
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
        assert_eq!(updated.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn test_process_review_task_complex_findings_propagation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        setup_git_repo(&path);
        setup_furnace_lock(&path);
        setup_agent_assets(&path);

        let (task, task_path, _, global_id) = setup_test_task(&path, "S0015", "B001", "T10");

        // Write a dummy finding log entry
        let findings_dir = path.join("forge/_runtime/tasks").join(&global_id);
        std::fs::create_dir_all(&findings_dir).unwrap();

        // We write custom logs to findings.log to check findings propagation coverage
        let entry = r#"{"ts":12345,"agent":"test","type":"VERDICT","verdict":"APPROVED","details":"all good"}"#;
        std::fs::write(findings_dir.join("findings.log"), entry).unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = std::io::Cursor::new(b"y\n");

        // Executor does nothing but succeeds
        let res = process_review_task_inner(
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
}
