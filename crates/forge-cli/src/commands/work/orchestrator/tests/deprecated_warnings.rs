use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus, write_task};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_deprecated_cleanup_warnings() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let global_id = "S0001-B001-T01";

    // Create a DEPRECATED task
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let task_path = b_dir.join("T01.md");
    let task = registry::Task {
        id: "T01".to_string(),
        blueprint: "B001".to_string(),
        specification: "S0001".to_string(),
        status: TaskStatus::Deprecated,
        ..Default::default()
    };
    write_task(&task_path, &task, None).unwrap();

    // Update manifest: T01 as Deprecated
    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest: registry::Manifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    // Create a workspace and mark it as problematic
    let workspace_path = path.join("forge/_runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    // On Unix, we can make it non-writable to fail removal
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&workspace_path).unwrap().permissions();
        perms.set_mode(0o555); // Read and execute only
        fs::set_permissions(&workspace_path, perms).unwrap();
    }

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"n\n");
    let executor = MockExecutor::new(true);

    let result =
        run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;

    // Reset permissions so tempdir can cleanup
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&workspace_path).unwrap().permissions();
        perms.set_mode(0o755);
        let _ = fs::set_permissions(&workspace_path, perms);
    }

    assert!(result.is_ok());
    let output = String::from_utf8_lossy(&buffer);
    assert!(output.contains("Warning: Failed to remove worktree"));
}

#[tokio::test]
async fn test_orchestrator_archival_sweep_failure() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    let global_id = "S0001-B001-T01";
    let manifest_path = path.join("forge/registry/manifest.json");

    // Task T01 is READY initially (set by setup_test_hierarchy)

    // Create a workspace to trigger cleanup
    let workspace_path = path.join("forge/_runtime/workspaces").join(global_id);
    fs::create_dir_all(&workspace_path).unwrap();

    // Make forge/archives/global_id a file to fail archival sweep (create_dir_all)
    let archival_task_dir = path.join("forge/archives").join(global_id);
    fs::create_dir_all(archival_task_dir.parent().unwrap()).unwrap();
    fs::write(&archival_task_dir, "not a dir").unwrap();

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"y\n");

    // Custom MockExecutor that marks T01 as Deprecated in the manifest
    struct DeprecateMock {
        manifest_path: std::path::PathBuf,
    }
    impl crate::commands::work::worker::executor::AgentExecutor for DeprecateMock {
        async fn start(
            &self,
            config: crate::commands::work::worker::executor::SpawnConfig<'_>,
        ) -> anyhow::Result<crate::commands::work::worker::executor::AgentProcess> {
            if config.task_id == Some("T01") {
                let mut manifest: forge_core::registry::Manifest =
                    serde_json::from_str(&std::fs::read_to_string(&self.manifest_path).unwrap())
                        .unwrap();
                manifest.specifications[0].blueprints[0].tasks[0].status =
                    forge_core::registry::TaskStatus::Deprecated;
                std::fs::write(
                    &self.manifest_path,
                    serde_json::to_string(&manifest).unwrap(),
                )
                .unwrap();

                // Update pulse too
                let mut pulse = forge_core::registry::TaskPulse::default();
                let context = forge_core::registry::pulse::PulseContext {
                    status: Some(forge_core::registry::TaskStatus::Deprecated),
                    ..Default::default()
                };
                pulse.context = Some(context);
                let project_root = self.manifest_path.parent().unwrap().parent().unwrap();
                pulse
                    .write(
                        project_root,
                        config
                            .global_id
                            .expect("global_id missing in DeprecateMock"),
                    )
                    .unwrap();
            }

            let (tx, rx) = tokio::sync::oneshot::channel();
            let _ = tx.send(Ok(std::process::ExitStatus::from_raw(0)));
            Ok(crate::commands::work::worker::executor::AgentProcess {
                stdout: None,
                stderr: None,
                exit_status: rx,
            })
        }
    }

    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    #[cfg(windows)]
    compile_error!("This test needs to be adapted for Windows ExitStatus creation");

    let executor = DeprecateMock { manifest_path };

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

    let output = String::from_utf8_lossy(&buffer);
    println!("DEBUG OUTPUT:\n{}", output);

    assert!(result.is_ok());
    assert!(output.contains("Warning: Archival sweep failed"));
}

#[tokio::test]
async fn test_orchestrator_tasks_dir_missing() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);

    // Update manifest to have no tasks for B001
    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest_json = r#"{
        "project":"T",
        "version":"1",
        "specifications":[
            {
                "id":"S0001",
                "title":"S1",
                "blueprints":[
                    {
                        "id":"B001",
                        "title":"B1",
                        "tasks":[]
                    }
                ]
            }
        ]
    }"#;
    fs::write(&manifest_path, manifest_json).unwrap();

    // Remove tasks dir
    let tasks_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    if tasks_dir.exists() {
        fs::remove_dir_all(&tasks_dir).unwrap();
    }

    let mut buffer = Vec::new();
    let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let reader = std::io::Cursor::new(b"n\n");
    let executor = MockExecutor::new(true);

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}
