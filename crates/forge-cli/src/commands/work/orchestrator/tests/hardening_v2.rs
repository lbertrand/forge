use super::{setup_test_agents, setup_test_hierarchy};
use crate::commands::work::orchestrator::run_with_writer_inner;
use crate::commands::work::tests::setup_test_repo;
use crate::commands::work::worker::MockExecutor;
use forge_core::registry::{self, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::io::Cursor;
use tempfile::tempdir;

#[tokio::test]
async fn test_orchestrator_mega_hardening() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // 1. Hit early shutdown check
    {
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(true);
        let mut buffer = Vec::new();
        let executor = MockExecutor::new(true);
        let _ = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut buffer,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;
    }

    // 2. Hit spec_dir missing
    {
        let spec_dir = path.join("forge/registry/specifications/S0001");
        fs::remove_dir_all(&spec_dir).unwrap();
        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true);
        let _ = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut buffer,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;
        setup_test_hierarchy(&path); // Restore
    }

    // 3. Hit DEPRECATED task cleanup & failure paths
    {
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        let global_id = "S0001-B001-T01";
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        // Create workspace and runtime dir to trigger cleanup
        let workspace_path = path.join("forge/.runtime/workspaces").join(global_id);
        fs::create_dir_all(&workspace_path).unwrap();

        // Make workspace_path unremovable to trigger warning
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&workspace_path, fs::Permissions::from_mode(0o555));
        }

        let mut buffer = Vec::new();
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true);

        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let _ = tx.send(true);
        });

        let _ = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut buffer,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&workspace_path, fs::Permissions::from_mode(0o755));
        }

        // Restore
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Ready;
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();
    }

    // 4. Hit DEAD-LETTER missing file
    {
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let _ = fs::remove_file(&task_path);

        let mut buffer = Vec::new();
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true);

        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let _ = tx.send(true);
        });

        let _ = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut buffer,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;

        setup_test_hierarchy(&path);
    }

    // 5. Hit DEAD-LETTER unreadable file
    {
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&task_path, fs::Permissions::from_mode(0o000));
        }

        let mut buffer = Vec::new();
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true);

        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let _ = tx.send(true);
        });

        let _ = run_with_writer_inner(
            &executor,
            path.clone(),
            &mut buffer,
            Cursor::new(b""),
            shutdown_rx,
        )
        .await;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&task_path, fs::Permissions::from_mode(0o644));
        }
    }
}
