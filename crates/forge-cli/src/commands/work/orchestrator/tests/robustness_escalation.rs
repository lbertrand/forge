use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::TaskStatus;
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_robustness_dead_letter_disappeared_from_all_tasks() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Initial state: Only T01 (Ready)
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");

    tokio::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        // Update manifest to include a DeadLetter task T02
        let mut manifest: forge_core::registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks.push(
            forge_core::registry::manifest::TaskEntry {
                id: "T02".to_string(),
                title: "T2".to_string(),
                status: TaskStatus::DeadLetter,
                ..Default::default()
            },
        );
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight."));
}

#[tokio::test]
async fn test_orchestrator_robustness_stuck_disappeared_from_all_tasks() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Initial state: Only T01 (Ready)
    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let manifest_path = path.join("forge/registry/manifest.json");

    tokio::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        // Update manifest to include a Stuck task T02
        let mut manifest: forge_core::registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks.push(
            forge_core::registry::manifest::TaskEntry {
                id: "T02".to_string(),
                title: "T2".to_string(),
                status: TaskStatus::Stuck,
                ..Default::default()
            },
        );
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared after pre-flight."));
}

#[tokio::test]
async fn test_orchestrator_robustness_dead_letter_unreadable() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Add T02 as Ready initially so it's populated in all_tasks
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let t02_path = b_dir.join("T02.md");
    fs::write(&t02_path, "# T02: T2\n\n## 1. EARS REQUIREMENTS\n").unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks.push(
        forge_core::registry::manifest::TaskEntry {
            id: "T02".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        },
    );
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n"); // Accept T01
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let t02_path_cloned = t02_path.clone();
    tokio::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        // Update manifest to change T02 to DeadLetter
        let mut manifest: forge_core::registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        for task in &mut manifest.specifications[0].blueprints[0].tasks {
            if task.id == "T02" {
                task.status = TaskStatus::DeadLetter;
            }
        }
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        // Make T02 file unreadable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&t02_path_cloned, fs::Permissions::from_mode(0o000)).unwrap();
        }
        #[cfg(not(unix))]
        {
            fs::write(&t02_path_cloned, "CORRUPTED").unwrap();
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&t02_path, fs::Permissions::from_mode(0o644));
    }

    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared or is unreadable after pre-flight"));
}

#[tokio::test]
async fn test_orchestrator_robustness_stuck_unreadable() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Add T02 as Ready initially so it's populated in all_tasks
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let t02_path = b_dir.join("T02.md");
    fs::write(&t02_path, "# T02: T2\n\n## 1. EARS REQUIREMENTS\n").unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks.push(
        forge_core::registry::manifest::TaskEntry {
            id: "T02".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        },
    );
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let executor = MockExecutor::new(true).with_delay(std::time::Duration::from_millis(100));
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n"); // Accept T01
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let t02_path_cloned = t02_path.clone();
    tokio::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        // Update manifest to change T02 to Stuck
        let mut manifest: forge_core::registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        for task in &mut manifest.specifications[0].blueprints[0].tasks {
            if task.id == "T02" {
                task.status = TaskStatus::Stuck;
            }
        }
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        // Make T02 file unreadable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&t02_path_cloned, fs::Permissions::from_mode(0o000)).unwrap();
        }
        #[cfg(not(unix))]
        {
            fs::write(&t02_path_cloned, "CORRUPTED").unwrap();
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&t02_path, fs::Permissions::from_mode(0o644));
    }

    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task file disappeared or is unreadable after pre-flight"));
}

#[tokio::test]
async fn test_orchestrator_robustness_deprecated_cleanup_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a DEPRECATED task
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Create a workspace directory that is NOT a worktree
    let workspace_path = path.join("forge/_runtime/workspaces/S0001-B001-T01");
    fs::create_dir_all(&workspace_path).unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Failed to remove worktree"));
}

#[tokio::test]
async fn test_orchestrator_robustness_archival_sweep_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Create a DEPRECATED task
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Create a task runtime dir to trigger archival
    let global_id = "S0001-B001-T01";
    let task_runtime_dir = path.join("forge/_runtime/tasks").join(global_id);
    fs::create_dir_all(&task_runtime_dir).unwrap();
    fs::write(task_runtime_dir.join("agent.log"), "some log").unwrap();

    // Make the archive directory un-creatable to trigger failure
    // Actually, making forge/archives a file will make create_dir_all fail
    fs::write(path.join("forge/archives"), "NOT A DIR").unwrap();

    let executor = MockExecutor::new(true);
    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let result =
        run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;

    // Cleanup so other tests don't fail
    let _ = fs::remove_file(path.join("forge/archives"));

    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Archival sweep failed"));
}

#[tokio::test]
async fn test_orchestrator_robustness_promote_in_flight_deletion() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // T01 is Ready.
    // T02 is Pending and depends on T01.
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: forge_core::registry::Manifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();

    manifest.specifications[0].blueprints[0].tasks.push(
        forge_core::registry::manifest::TaskEntry {
            id: "T02".to_string(),
            title: "Task 2".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T01".to_string()],
            ..Default::default()
        },
    );
    // Ensure T01 is first
    manifest.production_schedule = Some(vec![
        "S0001-B001-T01".to_string(),
        "S0001-B001-T02".to_string(),
    ]);
    fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    let t02_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
    fs::write(&t02_path, "# T02: Task 2\n\n## 1. EARS REQUIREMENTS\n").unwrap();

    // Use a custom executor that deletes T02 and removes its dependency when T01 is started.
    struct DeletingExecutor {
        target: std::path::PathBuf,
        manifest_path: std::path::PathBuf,
        call_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }
    impl crate::commands::work::worker::AgentExecutor for DeletingExecutor {
        async fn start(
            &self,
            _config: crate::commands::work::worker::SpawnConfig<'_>,
        ) -> anyhow::Result<crate::commands::work::worker::executor::AgentProcess> {
            self.call_count
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

            // 1. Delete the task file
            let _ = fs::remove_file(&self.target);

            // 2. Remove dependency in manifest so it becomes promotable
            let mut manifest: forge_core::registry::Manifest =
                serde_json::from_str(&fs::read_to_string(&self.manifest_path).unwrap()).unwrap();
            for task in &mut manifest.specifications[0].blueprints[0].tasks {
                if task.id == "T02" {
                    task.depends_on.clear();
                }
            }
            fs::write(
                &self.manifest_path,
                serde_json::to_string(&manifest).unwrap(),
            )
            .unwrap();

            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(not(unix))]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));

            Ok(crate::commands::work::worker::executor::AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let executor = DeletingExecutor {
        target: t02_path,
        manifest_path: manifest_path.clone(),
        call_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    };

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    tokio::spawn(async move {
        // Wait for at least one loop iteration
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Failed to promote task"));
}

#[tokio::test]
async fn test_orchestrator_robustness_promote_missing_context() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();

    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let manifest_path = path.join("forge/registry/manifest.json");

    // Use a custom executor that adds T02 to manifest when T01 is started.
    struct AddingExecutor {
        manifest_path: std::path::PathBuf,
        call_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }
    impl crate::commands::work::worker::AgentExecutor for AddingExecutor {
        async fn start(
            &self,
            _config: crate::commands::work::worker::SpawnConfig<'_>,
        ) -> anyhow::Result<crate::commands::work::worker::executor::AgentProcess> {
            self.call_count
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

            // Add T02 to manifest mid-loop
            let mut manifest: forge_core::registry::Manifest =
                serde_json::from_str(&fs::read_to_string(&self.manifest_path).unwrap()).unwrap();
            manifest.specifications[0].blueprints[0].tasks.push(
                forge_core::registry::manifest::TaskEntry {
                    id: "T02".to_string(),
                    title: "Task 2".to_string(),
                    status: TaskStatus::Pending,
                    ..Default::default()
                },
            );
            fs::write(
                &self.manifest_path,
                serde_json::to_string(&manifest).unwrap(),
            )
            .unwrap();

            let (tx, rx) = tokio::sync::oneshot::channel();
            #[cfg(unix)]
            let status = {
                use std::os::unix::process::ExitStatusExt;
                std::process::ExitStatus::from_raw(0)
            };
            #[cfg(not(unix))]
            let status = unsafe { std::mem::transmute(0i32) };
            let _ = tx.send(Ok(status));

            Ok(crate::commands::work::worker::executor::AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    let executor = AddingExecutor {
        manifest_path: manifest_path.clone(),
        call_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    };

    let mut buffer = Vec::new();
    let reader = std::io::Cursor::new(b"y\n");
    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let _ = tx.send(true);
    });

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    assert!(result.is_ok());

    let output = String::from_utf8(buffer).unwrap();
    assert!(output.contains("Warning: Task context missing during promotion."));
}
