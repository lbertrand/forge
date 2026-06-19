use super::*;
use crate::commands::work::worker::{
    MockExecutor, TaskPulsePaths, WorkerResult, handle_task_error,
};
use forge_core::registry::{Task, TaskPulse, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

struct EnvGuard;

impl Drop for EnvGuard {
    fn drop(&mut self) {
        unsafe {
            std::env::remove_var("FORGE_TRANSIENT_BACKOFF_SECS");
            std::env::remove_var("FORGE_FORCE_CLI");
            std::env::remove_var("FORGE_OTHER_CLI_BINARY");
            std::env::remove_var("FORGE_AGY_BINARY");
        }
    }
}

mod when_handling_task_errors {
    use super::*;

    #[tokio::test]
    async fn should_return_soft_failure_for_basic_errors() {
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

        let ws_path = root.join(format!("forge/_runtime/workspaces/{}", global_id));
        fs::create_dir_all(&ws_path).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            workspace_path: &ws_path,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let res = handle_task_error(
            &MockExecutor::new(true),
            paths,
            anyhow::anyhow!("test"),
            &tx,
            "smith",
            TaskStatus::Ready,
            tokio::sync::watch::channel(false).1,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);

        let updated = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Ready);
    }

    #[tokio::test]
    async fn should_transition_to_stuck_on_dead_letter_threshold() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let _env_guard = EnvGuard;
        let temp = tempdir().unwrap();
        let root = temp.path();

        setup_mock_cli_provider(root, 0);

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

        let ws_path = root.join(format!("forge/_runtime/workspaces/{}", global_id));
        fs::create_dir_all(&ws_path).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            workspace_path: &ws_path,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let res = handle_task_error(
            &MockExecutor::new(true),
            paths,
            anyhow::anyhow!("test"),
            &tx,
            "smith",
            TaskStatus::Ready,
            tokio::sync::watch::channel(false).1,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);

        let updated = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Stuck);
    }

    #[tokio::test]
    async fn should_not_increment_failure_count_on_transient_error() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let _env_guard = EnvGuard;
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

        let ws_path = root.join(format!("forge/_runtime/workspaces/{}", global_id));
        fs::create_dir_all(&ws_path).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            workspace_path: &ws_path,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

        // Zero backoff for test speed
        unsafe {
            std::env::set_var("FORGE_TRANSIENT_BACKOFF_SECS", "0");
        }

        // Transient rate limit error — should NOT increment failure_count or move to DEAD-LETTER
        let res = handle_task_error(
            &MockExecutor::new(true),
            paths,
            anyhow::anyhow!("502 Bad Gateway"),
            &tx,
            "smith",
            TaskStatus::Ready,
            tokio::sync::watch::channel(false).1,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);

        // Task status should be transitioned to fallback_status (Ready)
        let updated = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Ready);

        // failure_count should still be 4 — not incremented
        let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
        assert_eq!(updated_pulse.context.unwrap().failure_count, 4);
    }

    #[tokio::test]
    async fn should_treat_silence_timeout_as_transient() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let _env_guard = EnvGuard;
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

        let ws_path = root.join(format!("forge/_runtime/workspaces/{}", global_id));
        fs::create_dir_all(&ws_path).unwrap();

        let paths = TaskPulsePaths {
            cwd: root,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            workspace_path: &ws_path,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

        unsafe {
            std::env::set_var("FORGE_TRANSIENT_BACKOFF_SECS", "0");
        }

        let res = handle_task_error(
            &MockExecutor::new(true),
            paths,
            anyhow::anyhow!("SMITH pulse failed: silence timeout (1200s) exceeded"),
            &tx,
            "smith",
            TaskStatus::Ready,
            tokio::sync::watch::channel(false).1,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);

        // failure_count should be 0 — silence timeout is transient
        let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
        let failure_count = updated_pulse.context.map(|c| c.failure_count).unwrap_or(0);
        assert_eq!(failure_count, 0);
    }

    #[tokio::test]
    async fn should_treat_econnreset_as_transient() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);
        let updated_pulse = TaskPulse::read(root, &global_id).unwrap();
        assert_eq!(updated_pulse.context.unwrap().failure_count, 0);
    }

    #[tokio::test]
    async fn should_propagate_findings_to_evidence() {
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
        let runtime_task_dir = root.join(format!("forge/_runtime/tasks/{}", global_id));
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
            workspace_path: &root.join("ws"),
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let res = handle_task_error(
            &MockExecutor::new(true),
            paths,
            anyhow::anyhow!("agent crashed"),
            &tx,
            "smith",
            TaskStatus::Ready,
            tokio::sync::watch::channel(false).1,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);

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
    async fn should_transition_to_stuck_on_permanent_failure() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let _env_guard = EnvGuard;
        let temp = tempdir().unwrap();
        let root = temp.path();

        setup_mock_cli_provider(root, 0);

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
        let runtime_task_dir = root.join(format!("forge/_runtime/tasks/{}", global_id));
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);
        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Stuck);
    }

    #[tokio::test]
    async fn should_transition_to_dead_letter_when_rework_count_limit_reached() {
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
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);
        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn should_correctly_identify_transient_and_quota_errors() {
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

        let transient_strings = [
            "rate limit",
            "429",
            "gaxioserror",
            "silence timeout",
            "hard timed out",
            "service unavailable",
            "503",
            "502",
            "econnreset",
        ];

        let fatal_quota_strings = [
            "terminalquotaerror",
            "quota_exhausted",
            "resource exhausted",
        ];

        for s in transient_strings.iter().chain(fatal_quota_strings.iter()) {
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
            .await
            .unwrap();

            let expected_result = if fatal_quota_strings.contains(s) {
                WorkerResult::Shutdown
            } else {
                WorkerResult::SoftFailure
            };

            assert_eq!(
                res, expected_result,
                "Error containing '{}' should be handled correctly",
                s
            );
        }
    }

    #[tokio::test]
    async fn should_append_new_findings_to_existing_evidence() {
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
        let runtime_task_dir = root.join(format!("forge/_runtime/tasks/{}", global_id));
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
            workspace_path: root,
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let (_shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let res = handle_task_error(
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

        assert_eq!(res, WorkerResult::SoftFailure);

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
    async fn should_treat_connection_reset_as_transient() {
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
        .await
        .unwrap();

        assert_eq!(
            res,
            WorkerResult::SoftFailure,
            "Connection reset should be transient"
        );
    }
}
