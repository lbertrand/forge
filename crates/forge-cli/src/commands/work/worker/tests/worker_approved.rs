use crate::commands::work::worker::{MockExecutor, WorkerResult, process_approved_task_inner};
use forge_core::registry::{Task, TaskStatus};
use std::io::Cursor;
use std::path::Path;
use tempfile::tempdir;

fn setup_test_env(
    path: &Path,
    spec_id: &str,
    bp_id: &str,
    task_id: &str,
    status: TaskStatus,
) -> std::path::PathBuf {
    let spec_dir = path.join(format!("forge/registry/specifications/{}", spec_id));
    let b_dir = spec_dir.join(format!("blueprints/{}/tasks", bp_id));
    std::fs::create_dir_all(&b_dir).unwrap();

    let task_path = b_dir.join(format!("{}.md", task_id));
    let task = Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        status,
        ..Default::default()
    };
    std::fs::write(&task_path, task.to_markdown()).unwrap();

    // Setup manifest.json (Source of Truth for status)
    let manifest_path = path.join("forge/registry/manifest.json");
    std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    let manifest = serde_json::json!({
        "project": "Forge",
        "version": "0.1.0",
        "specifications": [{
            "id": spec_id,
            "title": "Spec",
            "blueprints": [{
                "id": bp_id,
                "title": "BP",
                "tasks": [{
                    "id": task_id,
                    "title": "Title",
                    "status": status.to_string().to_uppercase()
                }]
            }]
        }]
    });
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Create a .git file or directory to help WorkspaceManager find the root
    let _ = std::fs::create_dir(path.join(".git"));

    task_path
}

mod when_processing_approved_tasks {
    use super::*;

    #[tokio::test]
    async fn should_successfully_process_approved_task_wrapper() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Approved);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED");
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = crate::commands::work::worker::process_approved_task(
            &executor,
            path.clone(),
            task,
            task_path,
            tx,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
    }

    #[tokio::test]
    async fn should_succeed_on_completed_pulse_execution() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Approved);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let executor = MockExecutor::new(true).with_stdout("pulse COMPLETED");
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = process_approved_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            spec_id.to_string(),
            tx,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);

        // Verify messages
        let mut messages = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            messages.push(msg);
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Integration pulse START")),
            "Missing START message in {:?}",
            messages
        );
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Integration pulse FINISHED")),
            "Missing FINISHED message in {:?}",
            messages
        );
    }

    #[tokio::test]
    async fn should_skip_processing_when_task_status_is_incorrect() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Ready);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();
        let executor = MockExecutor::new(true);
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = process_approved_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            spec_id.to_string(),
            tx,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
        assert_eq!(
            executor
                .call_count
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn should_return_soft_failure_on_executor_error() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Approved);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };

        // Setup pulse and findings dir for handle_task_error
        let runtime_dir = path.join(format!("forge/_runtime/tasks/{}", global_id));
        std::fs::create_dir_all(&runtime_dir).unwrap();
        std::fs::write(
            runtime_dir.join("pulse.json"),
            "{\"context\":{\"status\":\"APPROVED\",\"phase\":\"IMPLEMENTATION\",\"failure_count\":0}}",
        )
        .unwrap();

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();
        // Executor fails
        let executor = MockExecutor::with_error("Agent failed");
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = process_approved_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            spec_id.to_string(),
            tx,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);
        assert_eq!(
            executor
                .call_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[tokio::test]
    async fn should_return_soft_failure_on_transient_executor_error() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Approved);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();
        // Executor returns transient error
        let executor = MockExecutor::with_error("502 Bad Gateway");
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = process_approved_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            spec_id.to_string(),
            tx,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::SoftFailure);
    }

    #[tokio::test]
    async fn should_skip_processing_in_wrapper_when_status_is_incorrect() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Ready);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();
        let executor = MockExecutor::new(true);
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = crate::commands::work::worker::process_approved_task(
            &executor,
            path.clone(),
            task,
            task_path,
            tx,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Success);
    }

    #[tokio::test]
    async fn should_fail_if_unable_to_read_task_initially() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        // Path exists but is a directory, making read_task fail
        let task_path = path.join("not_a_file");
        std::fs::create_dir_all(&task_path).unwrap();

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();
        let executor = MockExecutor::new(true);
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = process_approved_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            spec_id.to_string(),
            tx,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;

        assert!(res.is_err());
    }

    #[tokio::test]
    async fn should_fail_if_task_is_deleted_during_execution() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let task_path = setup_test_env(&path, spec_id, bp_id, task_id, TaskStatus::Approved);

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Approved,
            ..Default::default()
        };

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();

        // Executor that deletes the task file before finishing
        struct DeletingExecutor {
            task_path: std::path::PathBuf,
        }
        impl crate::commands::work::worker::AgentExecutor for DeletingExecutor {
            async fn start(
                &self,
                _config: crate::commands::work::worker::SpawnConfig<'_>,
            ) -> anyhow::Result<crate::commands::work::worker::executor::AgentProcess> {
                std::fs::remove_file(&self.task_path).unwrap();
                let (tx, rx) = tokio::sync::oneshot::channel();
                let _ = tx.send(Ok(std::process::ExitStatus::from_raw(0)));
                Ok(crate::commands::work::worker::executor::AgentProcess {
                    stdout: None,
                    stderr: None,
                    exit_status: rx,
                    pgid: None,
                })
            }
        }
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;

        let executor = DeletingExecutor {
            task_path: task_path.clone(),
        };
        let shutdown_rx = tokio::sync::watch::channel(false).1;

        let res = process_approved_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            spec_id.to_string(),
            tx,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;

        // Should fail at the end when trying to read the task again
        assert!(res.is_err());
    }
}
