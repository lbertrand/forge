use super::*;

pub mod idle {
    use super::setup_test_hierarchy;
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use tempfile::tempdir;

    use crate::commands::work::worker::RealExecutor;

    #[tokio::test]
    async fn test_orchestrator_idle_no_tasks() {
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
}

pub mod proposed {
    use crate::commands::work::worker::{
        TaskPulsePaths, WorkerResult, process_proposed_task_inner,
    };
    use forge_core::registry::TaskStatus;
    use std::io::Cursor;
    use tempfile::tempdir;

    #[test]
    fn test_orchestrator_handles_proposed_task_approve() {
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
        assert_eq!(result, WorkerResult::UserDeclined);

        // Task should now be Approved
        let updated = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Approved);
    }

    #[test]
    fn test_orchestrator_handles_proposed_task_decline() {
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
}

pub mod pulse {
    use super::setup_test_hierarchy;
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::pure::task_machine::TaskStatus;
    use forge_core::registry::{Task, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use std::process::Command;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_pulse_cycle() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);

        // Git repo required for workspace provisioning
        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.email", "test@example.com"])
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["config", "user.name", "Test"])
            .current_dir(&path)
            .output()
            .unwrap();
        fs::write(path.join("README.md"), "test").unwrap();
        Command::new("git")
            .args(["add", "."])
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .args(["commit", "-m", "init"])
            .current_dir(&path)
            .output()
            .unwrap();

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
        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok(), "run_with_writer failed: {:?}", result.err());
    }
}

pub mod promotion {
    use super::setup_test_hierarchy;
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use forge_core::pure::task_machine::TaskStatus;
    use forge_core::registry::{Task, write_task};
    use tempfile::tempdir;

    use crate::commands::work::worker::MockExecutor;

    #[tokio::test]
    async fn test_orchestrator_promotes_task() {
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
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Promoted 1 tasks to READY"));

        let updated = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated.status, TaskStatus::Ready);
    }
}

pub mod branches {
    use crate::commands::work::worker::{
        TaskPulsePaths, WorkerResult, process_proposed_task_inner,
    };
    use std::io::Cursor;
    use tempfile::tempdir;

    /// Verifies that the proposed worker correctly routes a PROPOSED task
    /// and transitions it to APPROVED when the director approves.
    #[test]
    fn test_orchestrator_main_loop_proposed_branch() {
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

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut stdout = Vec::new();
        // Director approves
        let reader = Cursor::new(b"y\n");

        let result = process_proposed_task_inner(paths, &tx, &mut stdout, reader).unwrap();
        assert_eq!(result, WorkerResult::UserDeclined);

        // The approval message should have been sent on the channel
        drop(tx);
        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages.iter().any(|m| m.contains("APPROVED")),
            "Expected APPROVED message, got: {:?}",
            messages
        );
    }
}

pub mod proposed_user_decline {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_user_declines_proposed() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("User declined to approve"));
    }
}

pub mod proposed_rework {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    use crate::commands::work::tests::setup_test_repo;
    use forge_core::pure::task_machine::PulsePhase;

    #[tokio::test]
    async fn test_orchestrator_proposed_rework() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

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

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        let output = String::from_utf8_lossy(&buffer);
        println!("DEBUG OUTPUT:\n{}", output);
        result.unwrap();
        assert!(output.contains("Task REJECTED by Director"));
    }
}

pub mod review_agent_run {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::io::Cursor;
    use tempfile::tempdir;
    use tokio::sync::watch;

    #[tokio::test]
    async fn test_dispatcher_review_task_path() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (_tx, shutdown_rx) = watch::channel(false);

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest = registry::read_manifest(&manifest_path).unwrap();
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

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }
}
