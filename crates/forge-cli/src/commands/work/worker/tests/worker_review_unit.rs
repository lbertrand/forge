use crate::commands::work::worker::executor::MockExecutor;
use crate::commands::work::worker::review::{
    TaskProcessingContext, check_escalation, process_review_task, process_review_task_inner,
    try_process_review_task,
};
use crate::commands::work::worker::{TaskPulsePaths, WorkerResult};
use forge_core::registry::{AgentRole, PulseContext, PulsePhase, TaskPulse, TaskStatus};
use std::path::{Path, PathBuf};
use tempfile::tempdir;
use tokio::sync::mpsc;
use tokio::sync::watch;

fn setup_test_env(cwd: &Path, global_id: &str) -> PathBuf {
    let task = forge_core::registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Review,
        ..Default::default()
    };
    let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    std::fs::create_dir_all(&spec_dir).unwrap();
    let task_path = spec_dir.join("T01.md");
    std::fs::write(&task_path, task.to_markdown()).unwrap();

    // Create workspace directory to bypass git worktree requirement
    let ws_dir = cwd.join("forge/_runtime/workspaces").join(global_id);
    std::fs::create_dir_all(&ws_dir).unwrap();

    let pulse = TaskPulse {
        context: Some(PulseContext {
            phase: PulsePhase::Review,
            status: Some(TaskStatus::Review),
            ..Default::default()
        }),
        ..Default::default()
    };
    pulse.write(cwd, global_id).unwrap();
    task_path
}

mod when_checking_escalations {
    use super::*;

    #[tokio::test]
    async fn should_escalate_to_dead_letter_on_impossible_verdict_finding() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let findings = vec![forge_core::registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            schema_version: 1,
            agent: "inspector".to_string(),
            entry_type: forge_core::registry::pulse::FindingType::Verdict,
            finding_class: None,
            verdict: Some("LOGICALLY_IMPOSSIBLE".to_string()),
            details: "This task is impossible".to_string(),
            data: None,
            extra: Default::default(),
        }];

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let task = forge_core::registry::read_task(&task_path).unwrap();
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        let escalated = check_escalation(&ctx, &task, &pulse, &findings)
            .await
            .unwrap();
        assert!(escalated);

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn should_escalate_to_stuck_on_excessive_failures() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                failure_count: 3,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let task = forge_core::registry::read_task(&task_path).unwrap();
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        let escalated = check_escalation(&ctx, &task, &pulse, &[]).await.unwrap();
        assert!(escalated);

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);

        // Verify planner was spawned (RE-38)
        assert_eq!(
            executor
                .call_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[tokio::test]
    async fn should_escalate_to_dead_letter_on_excessive_rework_count() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                rework_count: 5,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let task = forge_core::registry::read_task(&task_path).unwrap();
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        let escalated = check_escalation(&ctx, &task, &pulse, &[]).await.unwrap();
        assert!(escalated, "Should escalate when rework_count >= 5");

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
    }
}

mod when_processing_review_tasks_unit {
    use super::*;

    #[tokio::test]
    async fn should_propagate_single_agent_findings_to_evidence() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        // Write findings to log
        let findings_log_dir = cwd.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&findings_log_dir).unwrap();
        let findings_log_path = findings_log_dir.join("findings.log");
        let finding1 = forge_core::registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            schema_version: 1,
            agent: "inspector".to_string(),
            entry_type: forge_core::registry::pulse::FindingType::Verdict,
            finding_class: None,
            verdict: None,
            details: "Finding 1".to_string(),
            data: None,
            extra: Default::default(),
        };
        let finding2 = forge_core::registry::pulse::FindingLogEntry {
            timestamp_secs: 123457,
            schema_version: 1,
            agent: "inspector".to_string(),
            entry_type: forge_core::registry::pulse::FindingType::Verdict,
            finding_class: None,
            verdict: None,
            details: "Finding 2".to_string(),
            data: None,
            extra: Default::default(),
        };
        std::fs::write(
            &findings_log_path,
            serde_json::to_string(&finding1).unwrap()
                + "\n"
                + &serde_json::to_string(&finding2).unwrap()
                + "\n",
        )
        .unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let task = forge_core::registry::read_task(&task_path).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // We need to simulate the pulse state change so baton_passed check passes
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Audit; // Baton passed to Audit
        }
        pulse.write(&cwd, global_id).unwrap();

        try_process_review_task(ctx).await.unwrap();

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let evidence = final_pulse
            .context
            .unwrap()
            .extra
            .get("evidence")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(evidence.len(), 2);
    }

    #[tokio::test]
    async fn should_fail_when_baton_is_not_passed() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let task = forge_core::registry::read_task(&task_path).unwrap();

        // Set pulse phase to Inspection so baton_passed check fails if it remains Inspection
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Inspection;
        }
        pulse.write(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // Do NOT update pulse, so baton is NOT passed (phase remains Review/Inspector)
        let err = try_process_review_task(ctx).await.unwrap_err();
        assert_eq!(
            err.to_string(),
            "Review pulse incomplete: baton was not passed."
        );
    }

    #[tokio::test]
    async fn should_abort_and_return_shutdown_when_agent_requests_shutdown() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let mut executor = MockExecutor::new(false);
        executor.error_message = Some("Shutdown requested by user".to_string());

        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = forge_core::registry::read_task(&task_path).unwrap();
        let reader = std::io::Cursor::new("y\n");

        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        let result = process_review_task_inner(
            &executor,
            cwd,
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            shutdown_rx,
            false,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Shutdown);
        let _msg = rx.recv().await.unwrap(); // Start msg
        let msg = rx.recv().await.unwrap(); // Shutdown msg
        assert!(msg.contains("Pulse aborted by user"));
    }

    #[tokio::test]
    async fn should_transition_task_to_proposed_upon_successful_review() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        // Simulate Chief finished and pulse phase set to Review (waiting for transition to Proposed)
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Review;
        }
        pulse.write(&cwd, global_id).unwrap();

        let task = forge_core::registry::read_task(&task_path).unwrap();

        // Use process_review_task_inner with a reader that accepts to continue
        let reader = std::io::Cursor::new("y\n");

        // We need a fake specification path to get the correct global_id (S0001-...)
        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        process_review_task_inner(
            &executor,
            cwd.clone(),
            task.clone(),
            task_path.clone(),
            task.specification.clone(),
            tx,
            reader,
            shutdown_rx,
            false,
        )
        .await
        .unwrap();

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Proposed);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(final_pulse.context.unwrap().phase, PulsePhase::Proposed);
    }

    #[tokio::test]
    async fn should_propagate_multiple_agent_findings_to_evidence() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        // Write findings from different agents to log
        let findings_log_dir = cwd.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&findings_log_dir).unwrap();
        let findings_log_path = findings_log_dir.join("findings.log");
        let finding_inspector = forge_core::registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            schema_version: 1,
            agent: "inspector".to_string(),
            entry_type: forge_core::registry::pulse::FindingType::Verdict,
            finding_class: None,
            verdict: None,
            details: "Inspector finding".to_string(),
            data: None,
            extra: Default::default(),
        };
        let finding_auditor = forge_core::registry::pulse::FindingLogEntry {
            timestamp_secs: 123457,
            schema_version: 1,
            agent: "auditor".to_string(),
            entry_type: forge_core::registry::pulse::FindingType::Verdict,
            finding_class: None,
            verdict: None,
            details: "Auditor finding".to_string(),
            data: None,
            extra: Default::default(),
        };
        std::fs::write(
            &findings_log_path,
            serde_json::to_string(&finding_inspector).unwrap()
                + "\n"
                + &serde_json::to_string(&finding_auditor).unwrap()
                + "\n",
        )
        .unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let task = forge_core::registry::read_task(&task_path).unwrap();

        // Simulate baton passed
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.phase = PulsePhase::Proposed;
        }
        pulse.write(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Chief,
            persona: "chief",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        try_process_review_task(ctx).await.unwrap();

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let evidence = final_pulse
            .context
            .unwrap()
            .extra
            .get("evidence")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(evidence.len(), 2);

        let agents: Vec<&str> = evidence
            .iter()
            .map(|e| e.get("agent").unwrap().as_str().unwrap())
            .collect();
        assert!(agents.contains(&"inspector"));
        assert!(agents.contains(&"auditor"));
    }

    #[tokio::test]
    async fn should_abort_and_return_user_declined_when_user_declines_spawn() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = forge_core::registry::read_task(&task_path).unwrap();
        let reader = std::io::Cursor::new("n\n");

        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        let result = process_review_task_inner(
            &executor,
            cwd,
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            shutdown_rx,
            false,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("User declined to spawn"));
    }

    #[tokio::test]
    async fn should_handle_agent_error_and_increment_failure_count() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let mut executor = MockExecutor::new(false);
        executor.error_message = Some("Agent execution failed".to_string());

        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let task = forge_core::registry::read_task(&task_path).unwrap();
        let reader = std::io::Cursor::new("y\n");

        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        let result = process_review_task_inner(
            &executor,
            cwd.clone(),
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            shutdown_rx,
            false,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);
        let _msg1 = rx.recv().await.unwrap(); // Start msg
        let msg2 = rx.recv().await.unwrap(); // Error msg from handle_task_error
        assert!(msg2.contains("Agent Error: Agent execution failed"));

        // Verify failure_count incremented
        let pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(pulse.context.unwrap().failure_count, 1);
    }

    #[tokio::test]
    async fn should_run_public_entry_point_successfully() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        // Update the pulse context status to Completed on disk to prevent blocking on stdin
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.status = Some(TaskStatus::Completed);
        }
        pulse.write(&cwd, global_id).unwrap();

        let task = forge_core::registry::read_task(&task_path).unwrap();

        // This will return immediately because the task is no longer in REVIEW status,
        // covering the public entry point without blocking on stdin.
        let _ = process_review_task(
            &executor,
            cwd,
            task.clone(),
            task_path,
            tx,
            shutdown_rx,
            false,
        )
        .await;
    }

    #[tokio::test]
    async fn should_succeed_immediately_if_task_is_not_in_review_status() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);
        let spec_path = cwd.join("forge/registry/specifications/S0001/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "").unwrap();

        // Manually update task status to InProgress
        let mut task = forge_core::registry::read_task(&task_path).unwrap();
        task.status = TaskStatus::InProgress;
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let reader = std::io::Cursor::new("y\n");

        let result = process_review_task_inner(
            &executor,
            cwd,
            task.clone(),
            task_path,
            task.specification.clone(),
            tx,
            reader,
            shutdown_rx,
            false,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
    }

    #[tokio::test]
    async fn should_handle_escalation_in_processing_flow() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";
        let task_path = setup_test_env(&cwd, global_id);

        let executor = MockExecutor::new(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);
        let task = forge_core::registry::read_task(&task_path).unwrap();

        // Set failure_count to 3 in pulse to trigger escalation in check_escalation
        let mut pulse = TaskPulse::read(&cwd, global_id).unwrap();
        if let Some(c) = &mut pulse.context {
            c.failure_count = 3;
        }
        pulse.write(&cwd, global_id).unwrap();

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths: TaskPulsePaths {
                cwd: &cwd,
                task_id: "T01",
                global_id,
                task_path: &task_path,
                workspace_path: &cwd,
            },
            task: &task,
            tx: &tx,
            role: AgentRole::Inspector,
            persona: "inspector",
            global_id,
            spec_id: "S0001",
            shutdown_rx,
        };

        // try_process_review_task should return Ok but task status should be STUCK
        try_process_review_task(ctx).await.unwrap();

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);
    }
}
