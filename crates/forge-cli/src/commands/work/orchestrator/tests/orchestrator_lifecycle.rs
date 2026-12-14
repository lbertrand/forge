use super::*;

mod when_orchestrating_lifecycle {
    use super::*;

    mod when_idle {
        use super::*;
        use crate::commands::work::orchestrator::run_with_writer_inner;
        use crate::commands::work::worker::RealExecutor;
        use tempfile::tempdir;

        #[tokio::test]
        async fn should_report_facility_idle_when_no_tasks_are_promotable() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);

            // Mark the task as COMPLETED so it's not promotable
            let manifest_path = path.join("forge/registry/manifest.json");
            let mut manifest: forge_core::registry::Manifest =
                serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
            manifest.specifications[0].blueprints[0].tasks[0].status =
                forge_core::registry::TaskStatus::Completed;
            std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

            let mut buffer = Vec::new();
            let reader = std::io::Cursor::new(b"y\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let result =
                run_with_writer_inner(&RealExecutor, path, &mut buffer, reader, shutdown_rx).await;
            assert!(result.is_ok());
            let output = String::from_utf8(buffer).unwrap();
            assert!(output.contains("Facility IDLE"));
        }

        #[tokio::test]
        async fn should_halt_cleanly_when_all_quotas_exhausted_on_orchestrator_startup() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);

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

            let mut buffer = Vec::new();
            let reader = std::io::Cursor::new(b"");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let result =
                run_with_writer_inner(&RealExecutor, path, &mut buffer, reader, shutdown_rx).await;
            assert!(result.is_ok());
            let output = String::from_utf8(buffer).unwrap();
            assert!(output.contains("All model quota categories are exhausted"));
            assert!(output.contains("Earliest reset timestamp:"));
        }
    }

    mod when_handling_proposed_tasks {
        use super::*;
        use crate::commands::work::orchestrator::run_with_writer_inner;
        use crate::commands::work::worker::{
            MockExecutor, TaskPulsePaths, WorkerResult, process_proposed_task_inner,
        };
        use forge_core::pure::task_machine::PulsePhase;
        use forge_core::registry::{self, TaskStatus, write_task};

        use std::io::Cursor;
        use tempfile::tempdir;

        #[test]
        fn should_approve_proposed_task_when_confirmed() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();

            // Setup minimal task hierarchy
            let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            std::fs::create_dir_all(&task_dir).unwrap();

            let task_path = task_dir.join("T01.md");
            let task = forge_core::registry::Task {
                id: "T01".into(),
                blueprint: "B001".into(),
                specification: "S0001".into(),
                title: "Test Task".into(),
                description: Some("Test task".into()),
                ears_requirements: vec!["Requirement 1".into()],
                ..Default::default()
            };
            forge_core::registry::write_task(&task_path, &task, None).unwrap();

            let pulse_dir = path.join("forge/_runtime/tasks/S0001-B001-T01");
            std::fs::create_dir_all(&pulse_dir).unwrap();
            std::fs::write(
                pulse_dir.join("pulse.json"),
                r#"{"context":{"phase":"PROPOSED","status":"PROPOSED"}}"#,
            )
            .unwrap();

            let workspace_path = path.join("forge/_runtime/workspaces/S0001-B001-T01");
            std::fs::create_dir_all(&workspace_path).unwrap();

            let paths = TaskPulsePaths {
                cwd: &path,
                task_id: "T01",
                global_id: "S0001-B001-T01",
                task_path: &task_path,
                workspace_path: &workspace_path,
            };

            let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
            let mut stdout = Vec::new();
            // Simulate director typing "y"
            let reader = Cursor::new(b"y\n");

            let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
            assert_eq!(result, WorkerResult::Success);

            // Task should now be Approved
            let updated = forge_core::registry::read_task(&task_path).unwrap();
            assert_eq!(updated.status, TaskStatus::Approved);
        }

        #[test]
        fn should_decline_proposed_task_when_user_declines() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();

            let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            std::fs::create_dir_all(&task_dir).unwrap();

            let task_path = task_dir.join("T01.md");
            let task = forge_core::registry::Task {
                id: "T01".into(),
                blueprint: "B001".into(),
                specification: "S0001".into(),
                title: "Test Task".into(),
                description: Some("Test task".into()),
                ears_requirements: vec!["Requirement 1".into()],
                ..Default::default()
            };
            forge_core::registry::write_task(&task_path, &task, None).unwrap();

            let workspace_path = path.join("forge/_runtime/workspaces/S0001-B001-T01");
            std::fs::create_dir_all(&workspace_path).unwrap();

            let paths = TaskPulsePaths {
                cwd: &path,
                task_id: "T01",
                global_id: "S0001-B001-T01",
                task_path: &task_path,
                workspace_path: &workspace_path,
            };

            let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
            let mut stdout = Vec::new();
            // Simulate director typing "n"
            let reader = Cursor::new(b"n\n");

            let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
            assert_eq!(result, WorkerResult::UserDeclined);
        }

        #[test]
        fn should_transition_proposed_task_to_approved_and_send_message() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();

            let task_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            std::fs::create_dir_all(&task_dir).unwrap();

            let task_path = task_dir.join("T01.md");
            let task = forge_core::registry::Task {
                id: "T01".into(),
                blueprint: "B001".into(),
                specification: "S0001".into(),
                title: "Test Task".into(),
                description: Some("Test task".into()),
                ears_requirements: vec!["Requirement 1".into()],
                ..Default::default()
            };
            forge_core::registry::write_task(&task_path, &task, None).unwrap();

            let pulse_dir = path.join("forge/_runtime/tasks/S0001-B001-T01");
            std::fs::create_dir_all(&pulse_dir).unwrap();
            std::fs::write(
                pulse_dir.join("pulse.json"),
                r#"{"context":{"phase":"PROPOSED","status":"PROPOSED"}}"#,
            )
            .unwrap();

            let workspace_path = path.join("forge/_runtime/workspaces/S0001-B001-T01");
            std::fs::create_dir_all(&workspace_path).unwrap();

            let paths = TaskPulsePaths {
                cwd: &path,
                task_id: "T01",
                global_id: "S0001-B001-T01",
                task_path: &task_path,
                workspace_path: &workspace_path,
            };

            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let mut stdout = Vec::new();
            // Director approves
            let reader = Cursor::new(b"y\n");

            let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
            assert_eq!(result, WorkerResult::Success);

            // The approval message should have been sent on the channel
            drop(tx);
            let mut messages = Vec::new();
            while let Ok(msg) = rx.try_recv() {
                messages.push(msg);
            }
            assert!(
                messages.iter().any(|m| m.contains("APPROVED")),
                "Expected APPROVED message, got: {messages:?}"
            );
        }

        #[tokio::test]
        async fn should_report_user_decline_when_prompted() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);
            setup_test_agents(&path);

            // Create a PROPOSED task
            let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            let task_path = b_dir.join("T01.md");
            let task = registry::Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
                status: TaskStatus::Proposed,
                ..Default::default()
            };
            write_task(&task_path, &task, None).unwrap();

            // Update manifest: T01 as Proposed
            let manifest_path = path.join("forge/registry/manifest.json");
            let mut manifest: registry::Manifest =
                serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
            manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
            std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

            let mut buffer = Vec::new();
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"n\n"); // User declines
            let executor = MockExecutor::new(true);

            let result =
                run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

            assert!(result.is_ok());
            let output = String::from_utf8_lossy(&buffer);
            assert!(output.contains("User declined to approve"));
        }

        #[tokio::test]
        async fn should_reject_and_request_rework_when_rework_is_requested() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);
            setup_test_agents(&path);
            crate::commands::work::tests::setup_test_repo(&path);

            // Create a PROPOSED task
            let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
            let task_path = b_dir.join("T01.md");
            let task = registry::Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
                status: TaskStatus::Proposed,
                ..Default::default()
            };
            write_task(&task_path, &task, None).unwrap();

            // Update manifest: T01 as Proposed
            let manifest_path = path.join("forge/registry/manifest.json");
            let mut manifest: registry::Manifest =
                serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
            manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Proposed;
            std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

            // Set status to Proposed via pulse and set initial phase to PROPOSED
            let mut pulse = forge_core::registry::TaskPulse::default();
            let mut context = forge_core::registry::pulse::PulseContext {
                phase: PulsePhase::Proposed,
                ..Default::default()
            };
            context.extra.insert(
                "status".to_string(),
                serde_json::to_value(TaskStatus::Proposed).unwrap(),
            );
            pulse.context = Some(context);
            pulse.write(&path, "S0001-B001-T01").unwrap();

            let mut buffer = Vec::new();
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let reader = std::io::Cursor::new(b"r\nfix it\n"); // User requests rework
            let executor = MockExecutor::new(true);

            let result =
                run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

            let output = String::from_utf8_lossy(&buffer);
            result.unwrap();
            assert!(output.contains("Task REJECTED by Director"));
        }
    }

    mod when_running_pulse_cycles {
        use super::*;
        use crate::commands::work::orchestrator::run_with_writer_inner;
        use crate::commands::work::worker::MockExecutor;
        use forge_core::pure::task_machine::TaskStatus;
        use forge_core::registry::{Task, write_task};

        use std::process::Command;
        use tempfile::tempdir;

        #[tokio::test]
        async fn should_complete_a_pulse_cycle_successfully() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);

            // Git repo required for workspace provisioning.
            crate::commands::work::tests::setup_test_repo_with_readme(&path);

            let task = Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                status: TaskStatus::Ready,
                ..Default::default()
            };
            let task_path =
                path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            write_task(&task_path, &task, None).unwrap();

            // Commit the task file so it exists in the worktree
            Command::new("git")
                .args(["add", "."])
                .current_dir(&path)
                .output()
                .unwrap();
            Command::new("git")
                .args(["commit", "-m", "add task"])
                .current_dir(&path)
                .output()
                .unwrap();

            let mut buffer = Vec::new();
            let reader = std::io::Cursor::new(b"y\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let executor = MockExecutor::new(true);
            let result =
                run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
            assert!(result.is_ok(), "run_with_writer failed: {:?}", result.err());
        }
    }

    mod when_promoting_tasks {
        use super::*;
        use crate::commands::work::orchestrator::run_with_writer_inner;
        use crate::commands::work::worker::MockExecutor;
        use forge_core::pure::task_machine::TaskStatus;
        use forge_core::registry::{Task, write_task};
        use tempfile::tempdir;

        #[tokio::test]
        async fn should_promote_pending_tasks_to_ready() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);

            let task = Task {
                id: "T01".to_string(),
                blueprint: "B001".to_string(),
                status: TaskStatus::Pending,
                ..Default::default()
            };
            let task_path =
                path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            write_task(&task_path, &task, None).unwrap();

            let mut buffer = Vec::new();
            let reader = std::io::Cursor::new(b"n\n"); // Decline spawning after promotion
            // The governor should promote the task and then prompt for spawn.
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
            let executor = MockExecutor::new(true);
            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx)
                    .await;

            let output = String::from_utf8(buffer).unwrap();
            assert!(output.contains("Promoted 1 tasks to READY"));

            let updated = forge_core::registry::read_task(&task_path).unwrap();
            assert_eq!(updated.status, TaskStatus::Ready);
            assert!(
                !path
                    .join("forge/_runtime/workspaces/S0001-B001-T01")
                    .exists(),
                "Worktree must not be created when user declines at orchestrator level"
            );
        }
    }

    mod when_reviewing_tasks {
        use super::*;
        use crate::commands::work::orchestrator::run_with_writer_inner;
        use crate::commands::work::worker::MockExecutor;
        use forge_core::registry::{self, TaskStatus, write_task};

        use std::io::Cursor;
        use tempfile::tempdir;
        use tokio::sync::watch;

        #[tokio::test]
        async fn should_execute_review_task_path_successfully() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);
            setup_test_agents(&path);
            crate::commands::work::tests::setup_test_repo(&path);

            let (_tx, shutdown_rx) = watch::channel(false);

            let manifest_path = path.join("forge/registry/manifest.json");
            let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
            manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Review;
            registry::write_manifest(&manifest_path, &manifest).unwrap();

            let t01_path =
                path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            let mut t01 = registry::read_task(&t01_path).unwrap();
            t01.status = TaskStatus::Review;
            write_task(&t01_path, &t01, None).unwrap();

            // Prepare pulse for Chief
            let pulse = registry::TaskPulse {
                context: Some(registry::PulseContext {
                    phase: forge_core::pure::task_machine::PulsePhase::Review,
                    status: Some(TaskStatus::Review),
                    ..Default::default()
                }),
                ..Default::default()
            };
            pulse.write(&path, "S0001-B001-T01").unwrap();

            let executor = MockExecutor::new(true);
            let mut buffer = Vec::new();
            let reader = Cursor::new(b"y\n");

            let result =
                run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
            assert!(result.is_ok());
        }
    }

    mod when_reconciling_registry_state {
        use super::*;
        use crate::commands::work::orchestrator::run_with_writer_inner;
        use crate::commands::work::worker::MockExecutor;
        use forge_core::pure::task_machine::PulsePhase;
        use forge_core::registry::{self, TaskStatus, pulse::TaskPulse, write_task};

        use std::io::Cursor;
        use tempfile::tempdir;
        use tokio::sync::watch;

        #[tokio::test]
        async fn should_reconcile_ready_status_with_review_phase() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);
            setup_test_agents(&path);
            crate::commands::work::tests::setup_test_repo(&path);

            let (_tx, shutdown_rx) = watch::channel(false);

            let manifest_path = path.join("forge/registry/manifest.json");
            let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
            // Task status is InProgress, but pulse phase is Review (Inconsistent)
            manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::InProgress;
            registry::write_manifest(&manifest_path, &manifest).unwrap();

            let t01_path =
                path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
            let mut t01 = registry::read_task(&t01_path).unwrap();
            t01.status = TaskStatus::InProgress;
            write_task(&t01_path, &t01, None).unwrap();

            // Prepare inconsistent pulse (InProgress status but Review phase)
            let pulse = registry::TaskPulse {
                context: Some(registry::PulseContext {
                    phase: PulsePhase::Review,
                    status: Some(TaskStatus::InProgress),
                    ..Default::default()
                }),
                ..Default::default()
            };
            pulse.write(&path, "S0001-B001-T01").unwrap();

            let executor = MockExecutor::new(true);
            let mut buffer = Vec::new();
            // User types "n" to decline spawn
            let reader = Cursor::new(b"n\n");

            let result =
                run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx)
                    .await;
            assert!(result.is_ok());

            // Check that the pulse phase was repaired to ReworkRequired
            let repaired_pulse = TaskPulse::read(&path, "S0001-B001-T01").unwrap();
            assert_eq!(
                repaired_pulse.context.unwrap().phase,
                PulsePhase::ReworkRequired
            );
        }

        #[tokio::test]
        async fn should_prune_expired_archives_on_startup_and_respect_zero_retention() {
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            setup_test_hierarchy(&path);
            setup_test_agents(&path);

            let expired_dir = path.join("forge/_runtime/archives/S0000-B001-T01");
            std::fs::create_dir_all(&expired_dir).unwrap();
            let expired_log = expired_dir.join("old.log");
            std::fs::write(&expired_log, "expired").unwrap();
            std::process::Command::new("touch")
                .arg("-t")
                .arg("200001010000")
                .arg(&expired_log)
                .status()
                .unwrap();

            let fresh_dir = path.join("forge/_runtime/archives/S0000-B001-T02");
            std::fs::create_dir_all(&fresh_dir).unwrap();
            let fresh_log = fresh_dir.join("fresh.log");
            std::fs::write(&fresh_log, "fresh").unwrap();

            // 1. With archive_retention_days = 0, expired archive must remain untouched
            let manifest_path = path.join("forge/registry/manifest.json");
            let mut manifest: registry::Manifest =
                serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
            manifest.config.retention = Some(registry::manifest::RetentionPolicy {
                archive_retention_days: 0,
            });
            std::fs::write(
                &manifest_path,
                serde_json::to_string_pretty(&manifest).unwrap(),
            )
            .unwrap();

            let executor = MockExecutor::new(true);
            let mut buffer = Vec::new();
            let reader = Cursor::new(b"n\n");
            let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx)
                    .await;

            assert!(
                expired_log.exists(),
                "Expired archive should not be pruned when retention is 0"
            );
            assert!(fresh_log.exists());

            // 2. With retention = None (default 30 days), expired archive must be pruned
            manifest.config.retention = None;
            std::fs::write(
                &manifest_path,
                serde_json::to_string_pretty(&manifest).unwrap(),
            )
            .unwrap();

            let mut buffer2 = Vec::new();
            let reader2 = Cursor::new(b"n\n");
            let (_tx2, shutdown_rx2) = tokio::sync::watch::channel(false);

            let _ =
                run_with_writer_inner(&executor, path.clone(), &mut buffer2, reader2, shutdown_rx2)
                    .await;

            assert!(
                !expired_log.exists(),
                "Expired archive should be pruned under default retention"
            );
            assert!(!expired_dir.exists());
            assert!(fresh_log.exists(), "Fresh archive should be preserved");
        }
    }
}
