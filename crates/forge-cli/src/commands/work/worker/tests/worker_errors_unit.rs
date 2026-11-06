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
    async fn should_invalidate_persona_matrix_and_mark_model_exhausted_on_429_error() {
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
                phase: forge_core::registry::PulsePhase::Implementation,
                status: Some(TaskStatus::InProgress),
                failure_count: 0,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let runtime_dir = cwd.join("forge/_runtime");
        std::fs::create_dir_all(&runtime_dir).unwrap();

        let mut matrix = forge_core::pure::model_resolution::PersonaMatrix::default();
        matrix.assignments.insert(
            "smith".to_string(),
            forge_core::pure::model_resolution::PersonaModelConfig {
                model: "gemini-2.5-pro".to_string(),
                effort: "medium".to_string(),
            },
        );
        matrix.assignments.insert(
            "inspector".to_string(),
            forge_core::pure::model_resolution::PersonaModelConfig {
                model: "claude-3-7-sonnet".to_string(),
                effort: "high".to_string(),
            },
        );
        matrix.write_to_file(&runtime_dir).unwrap();

        let cache = forge_core::pure::model_resolution::quota::QuotaCache::new(
            1787000000,
            vec![
                forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                    category: "gemini-2.5-pro".to_string(),
                    limit_type: "Daily".to_string(),
                    percentage_remaining: Some(80),
                    is_exhausted: false,
                    reset_time: Some("2026-10-22T00:00:00Z".to_string()),
                },
                forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                    category: "claude-3-7-sonnet".to_string(),
                    limit_type: "Daily".to_string(),
                    percentage_remaining: Some(90),
                    is_exhausted: false,
                    reset_time: Some("2026-10-22T00:00:00Z".to_string()),
                },
            ],
        );
        cache.write_to_file(&runtime_dir).unwrap();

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

        let err = anyhow::anyhow!("HTTP 429: rate limit exceeded for model gemini-2.5-pro");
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

        assert!(
            forge_core::pure::model_resolution::PersonaMatrix::read_from_file(&runtime_dir)
                .is_none(),
            "persona_matrix.json must be removed on 429"
        );

        let updated_cache =
            forge_core::pure::model_resolution::quota::QuotaCache::read_from_file(&runtime_dir)
                .expect("quota cache must exist");
        let gemini_quota = updated_cache
            .quotas
            .iter()
            .find(|q| q.category == "gemini-2.5-pro")
            .expect("gemini quota must exist");
        assert!(gemini_quota.is_exhausted);
        assert_eq!(gemini_quota.percentage_remaining, Some(0));

        let claude_quota = updated_cache
            .quotas
            .iter()
            .find(|q| q.category == "claude-3-7-sonnet")
            .expect("claude quota must exist");
        assert!(!claude_quota.is_exhausted);
    }

    #[tokio::test]
    async fn should_output_earliest_reset_timestamp_and_shutdown_when_all_quotas_exhausted_on_transient_error()
     {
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
                phase: forge_core::registry::PulsePhase::Implementation,
                status: Some(TaskStatus::InProgress),
                failure_count: 0,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let runtime_dir = cwd.join("forge/_runtime");
        std::fs::create_dir_all(&runtime_dir).unwrap();

        let mut matrix = forge_core::pure::model_resolution::PersonaMatrix::default();
        matrix.assignments.insert(
            "smith".to_string(),
            forge_core::pure::model_resolution::PersonaModelConfig {
                model: "gemini-2.5-pro".to_string(),
                effort: "medium".to_string(),
            },
        );
        matrix.write_to_file(&runtime_dir).unwrap();

        let cache = forge_core::pure::model_resolution::quota::QuotaCache::new(
            1787000000,
            vec![
                forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                    category: "gemini-2.5-pro".to_string(),
                    limit_type: "Daily".to_string(),
                    percentage_remaining: Some(10),
                    is_exhausted: false,
                    reset_time: Some("2026-10-22T04:00:00Z".to_string()),
                },
                forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                    category: "claude-3-7-sonnet".to_string(),
                    limit_type: "Daily".to_string(),
                    percentage_remaining: Some(0),
                    is_exhausted: true,
                    reset_time: Some("2026-10-22T08:00:00Z".to_string()),
                },
            ],
        );
        cache.write_to_file(&runtime_dir).unwrap();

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

        let err = anyhow::anyhow!("HTTP 429: Rate limit reached");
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

        assert_eq!(result, WorkerResult::Shutdown);

        let msg = rx.recv().await.unwrap();
        assert!(msg.contains("All model quota categories are exhausted"));
        assert!(msg.contains("Earliest reset timestamp:"));
        assert!(msg.contains("1792641600") || msg.contains("2026-10-22T04:00:00Z"));
    }

    #[tokio::test]
    async fn should_output_earliest_reset_timestamp_and_shutdown_when_all_quotas_exhausted_on_fatal_quota_error()
     {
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
                phase: forge_core::registry::PulsePhase::Implementation,
                status: Some(TaskStatus::InProgress),
                failure_count: 0,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&cwd, global_id).unwrap();

        let runtime_dir = cwd.join("forge/_runtime");
        std::fs::create_dir_all(&runtime_dir).unwrap();

        let cache = forge_core::pure::model_resolution::quota::QuotaCache::new(
            1787000000,
            vec![forge_core::pure::model_resolution::quota::ModelQuotaInfo {
                category: "gemini-2.5-pro".to_string(),
                limit_type: "Daily".to_string(),
                percentage_remaining: Some(0),
                is_exhausted: true,
                reset_time: Some("2026-10-22T04:00:00Z".to_string()),
            }],
        );
        cache.write_to_file(&runtime_dir).unwrap();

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

        let err = anyhow::anyhow!("TerminalQuotaError: Resource Exhausted");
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

        assert_eq!(result, WorkerResult::Shutdown);

        let msg = rx.recv().await.unwrap();
        assert!(
            msg.contains("All model quota categories are exhausted")
                || msg.contains("Earliest reset timestamp")
        );
    }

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
            forge_core::registry::PulsePhase::Implementation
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

    #[tokio::test]
    async fn should_preserve_audit_phase_on_fatal_quota_error() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0007-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0007".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0007/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: forge_core::registry::PulsePhase::Audit,
                status: Some(TaskStatus::InProgress),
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

        let err = anyhow::anyhow!("RESOURCE_EXHAUSTED (code 429): Individual quota reached.");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "auditor",
            TaskStatus::InProgress,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Shutdown);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let ctx = final_pulse.context.unwrap();
        assert_eq!(ctx.phase, forge_core::registry::PulsePhase::Audit);
        assert_eq!(ctx.status, Some(TaskStatus::InProgress));

        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Preserving pulse phase: AUDIT"))
        );
    }

    #[tokio::test]
    async fn should_preserve_audit_phase_on_transient_error() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0007-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0007".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0007/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: forge_core::registry::PulsePhase::Audit,
                status: Some(TaskStatus::InProgress),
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

        let err = anyhow::anyhow!("502 Bad Gateway");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "auditor",
            TaskStatus::InProgress,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::SoftFailure);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let ctx = final_pulse.context.unwrap();
        assert_eq!(ctx.phase, forge_core::registry::PulsePhase::Audit);
        assert_eq!(ctx.status, Some(TaskStatus::InProgress));

        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Preserving pulse phase: AUDIT"))
        );
    }

    #[tokio::test]
    async fn should_preserve_inspection_phase_on_fatal_quota_error() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0007-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0007".to_string(),
            status: TaskStatus::InProgress,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0007/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: forge_core::registry::PulsePhase::Inspection,
                status: Some(TaskStatus::InProgress),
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

        let err = anyhow::anyhow!("RESOURCE_EXHAUSTED (code 429): Individual quota reached.");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "inspector",
            TaskStatus::InProgress,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Shutdown);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let ctx = final_pulse.context.unwrap();
        assert_eq!(ctx.phase, forge_core::registry::PulsePhase::Inspection);
        assert_eq!(ctx.status, Some(TaskStatus::InProgress));

        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Preserving pulse phase: INSPECTION"))
        );
    }

    #[tokio::test]
    async fn should_preserve_review_phase_on_fatal_quota_error() {
        let tmp = tempdir().unwrap();
        let cwd = tmp.path().to_path_buf();
        let global_id = "S0007-B001-T01";

        let task = forge_core::registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0007".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let spec_dir = cwd.join("forge/registry/specifications/S0007/blueprints/B001/tasks");
        std::fs::create_dir_all(&spec_dir).unwrap();
        let task_path = spec_dir.join("T01.md");
        std::fs::write(&task_path, task.to_markdown()).unwrap();

        let pulse = TaskPulse {
            context: Some(PulseContext {
                phase: forge_core::registry::PulsePhase::Review,
                status: Some(TaskStatus::Review),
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

        let err = anyhow::anyhow!("RESOURCE_EXHAUSTED (code 429): Individual quota reached.");
        let result = handle_task_error(
            &executor,
            paths,
            err,
            &tx,
            "chief",
            TaskStatus::Review,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Shutdown);

        let final_pulse = TaskPulse::read(&cwd, global_id).unwrap();
        let ctx = final_pulse.context.unwrap();
        assert_eq!(ctx.phase, forge_core::registry::PulsePhase::Review);
        assert_eq!(ctx.status, Some(TaskStatus::Review));

        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Preserving pulse phase: REVIEW"))
        );
    }
}
