use crate::commands::work::worker::errors::handle_task_error;
use crate::commands::work::worker::executor::MockExecutor;
use crate::commands::work::worker::{TaskPulsePaths, WorkerResult};
use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
use tempfile::tempdir;
use tokio::sync::mpsc;
use tokio::sync::watch;

mod when_handling_task_errors_in_worker {
    use super::*;

    #[tokio::test]
    async fn should_treat_transient_connection_reset_as_soft_failure() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 0,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let err = anyhow::anyhow!("Connection reset by peer (ECONNRESET)");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(final_pulse.context.unwrap().failure_count, 0);

        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("Transient error:"));
    }

    #[tokio::test]
    async fn should_treat_econnreset_as_transient_without_incrementing_failures() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 1,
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

        let err = anyhow::anyhow!("stream error: ec=1 message=\"ECONNRESET\"");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(final_pulse.context.unwrap().failure_count, 1); // It started at 1 and remains 1
    }

    #[tokio::test]
    async fn should_escalate_to_dead_letter_when_rework_limit_reached() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                rework_count: 5,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let result = handle_task_error(
            &executor,
            paths,
            anyhow::anyhow!("Failure during rework"),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::DeadLetter);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("REWORK THRESHOLD REACHED"));
    }

    #[tokio::test]
    async fn should_escalate_to_stuck_when_failure_limit_reached() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let result = handle_task_error(
            &executor,
            paths,
            anyhow::anyhow!("Third failure"),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);

        let final_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(final_task.status, TaskStatus::Stuck);
        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("FAILURE THRESHOLD REACHED"));

        assert_eq!(
            executor
                .call_count
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn should_propagate_verdict_findings_to_pulse_evidence() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let findings_log_dir = cwd.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&findings_log_dir).unwrap();
        let findings_log_path = findings_log_dir.join("findings.log");
        let finding = forge_core::registry::pulse::FindingLogEntry {
            timestamp_secs: 123456,
            schema_version: 1,
            agent: "smith".to_string(),
            entry_type: forge_core::registry::pulse::FindingType::Verdict,
            finding_class: None,
            verdict: None,
            details: "Crashed but saved this".to_string(),
            data: None,
            extra: Default::default(),
        };
        std::fs::write(
            &findings_log_path,
            serde_json::to_string(&finding).unwrap() + "\n",
        )
        .unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 0,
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

        let result = handle_task_error(
            &executor,
            paths,
            anyhow::anyhow!("Fatal crash"),
            &tx,
            "smith",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);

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

        assert_eq!(evidence.len(), 1);
        assert!(
            evidence[0]
                .get("details")
                .unwrap()
                .as_str()
                .unwrap()
                .contains("Crashed but saved this")
        );
    }

    #[tokio::test]
    async fn should_detect_ghost_pass_verdict() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let context = PulseContext {
            phase: forge_core::registry::PulsePhase::Implementation,
            ..Default::default()
        };
        let pulse = TaskPulse {
            context: Some(context),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        // Write a PASS finding for smith to trigger ghost_pass
        TaskPulse::append_finding(
            &cwd,
            global_id,
            forge_core::registry::FindingLogEntry {
                timestamp_secs: 100,
                schema_version: 1,
                agent: "SMITH".to_string(),
                entry_type: forge_core::registry::FindingType::Verdict,
                finding_class: None,
                verdict: Some("PASS".to_string()),
                details: "A ghost pass happened".to_string(),
                data: None,
                extra: Default::default(),
            },
        )
        .unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let err = anyhow::anyhow!("Ghost Error");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "SMITH",
            TaskStatus::Ready,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);
        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(messages.iter().any(|m| m.contains("GHOST PASS DETECTED")));

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        assert_eq!(
            final_pulse.context.unwrap().phase,
            forge_core::registry::PulsePhase::Idle
        );
    }

    #[tokio::test]
    async fn should_ignore_error_if_task_is_terminal() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0001-B001-T01";

        // Setup task file with status COMPLETED (since it is terminal)
        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        // Also setup manifest.json because get_task_status reads from it when pulse is missing
        let manifest_path = cwd.join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        let task_entry = forge_core::registry::manifest::TaskEntry {
            id: "T01".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        let mut bp = forge_core::registry::manifest::BlueprintEntry {
            id: "B001".to_string(),
            ..Default::default()
        };
        bp.tasks.push(task_entry);
        let mut spec = forge_core::registry::manifest::SpecificationEntry {
            id: "S0001".to_string(),
            ..Default::default()
        };
        spec.blueprints.push(bp);
        let mut manifest = forge_core::registry::manifest::Manifest {
            project: "test".to_string(),
            version: "0.1.0".to_string(),
            ..Default::default()
        };
        manifest.specifications.push(spec);
        forge_core::registry::manifest::write_manifest(&manifest_path, &manifest).unwrap();

        let executor = MockExecutor::new(true);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_, shutdown_rx) = watch::channel(false);

        let paths = TaskPulsePaths {
            cwd: &cwd,
            task_id: "T01",
            global_id,
            task_path: &task_path,
            workspace_path: &cwd,
        };

        let err = anyhow::anyhow!("Trailing Subagent Error");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "INTEGRATOR",
            TaskStatus::Approved,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Task is in terminal state"))
        );
    }
}
