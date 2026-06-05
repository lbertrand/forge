use super::*;

pub mod corrupted_manifest {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_fails_on_corrupted_manifest() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);

        // Corrupt the manifest
        let manifest_path = path.join("forge/registry/manifest.json");
        std::fs::write(&manifest_path, "{ invalid json").unwrap();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"n\n");
        let executor = MockExecutor::new(true);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        assert!(result.is_err());
    }
}

pub mod corrupted_task {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_fails_on_corrupted_task_file() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);

        // Corrupt the task file (invalid frontmatter)
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        std::fs::write(&task_path, "---\ninvalid yaml\n---").unwrap();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"n\n");
        let executor = MockExecutor::new(true);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        assert!(result.is_err());
    }
}

pub mod missing_vision {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_fails_on_missing_vision() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);

        // Delete vision.md
        let vision_path = path.join("forge/registry/vision.md");
        if vision_path.exists() {
            std::fs::remove_file(&vision_path).unwrap();
        }

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"n\n");
        let executor = MockExecutor::new(true);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Registry inconsistency audit failed")
        );
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("MISSING_FILE: Product Vision"));
    }
}

pub mod ears_warnings {
    use super::setup_test_hierarchy;
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::RealExecutor;
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_logs_ears_warnings() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_repo(&path);

        // Create a specification with invalid EARS syntax
        let spec_dir = path.join("forge/registry/specifications/S0001");
        let spec_path = spec_dir.join("specification.md");
        let spec_md = "# S0001\n\n## 2. FUNCTIONAL REQUIREMENTS\n- The system shall do something without a keyword.\n";
        fs::write(&spec_path, spec_md).unwrap();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"");

        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;

        let output = String::from_utf8_lossy(&buffer);
        assert!(result.is_ok());
        assert!(output.contains("EARS syntax warnings detected"));
        assert!(output.contains("The system shall do something without a keyword"));
    }
}

pub mod validation_errors {
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::RealExecutor;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_no_manifest() {
        let temp = tempdir().unwrap();
        let mut buffer = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let res = run_with_writer_inner(
            &RealExecutor,
            temp.path().to_path_buf(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("Manifest not found"));
    }
}

pub mod sync_check {
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_agents;
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    use crate::commands::work::worker::RealExecutor;

    #[tokio::test]
    async fn test_orchestrator_aborts_on_inconsistency() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_agents(&path);

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        // Manifest with a task that doesn't exist on disk
        let manifest = r#"{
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
                        "tasks":[{"id":"T01","title":"T1"}]
                    }
                ]
            }
        ]
    }"#;
        fs::write(reg_dir.join("manifest.json"), manifest).unwrap();

        let mut buffer: Vec<u8> = Vec::new();
        let reader = std::io::Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result = run_with_writer_inner(
            &RealExecutor,
            path.clone(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;

        assert!(result.is_err());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Registry inconsistencies detected"));
        assert!(output.contains("MISSING_FILE: Task S0001/B001/T01"));
    }
}

pub mod deadlocks {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::executor::AgentProcess;
    use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig};
    use forge_core::registry;
    use forge_core::test_utils::SERIAL_TEST;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_deadlock_error() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a cycle in manifest
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

        // T01 depends on T02
        manifest.specifications[0].blueprints[0].tasks[0].depends_on = vec!["T02".to_string()];

        // Add T02 depends on T01
        let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
        t2.id = "T02".to_string();
        t2.depends_on = vec!["T01".to_string()];
        manifest.specifications[0].blueprints[0].tasks.push(t2);

        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");

        // T01.md
        let task1 = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            depends_on: vec!["T02".to_string()],
            ..Default::default()
        };
        std::fs::write(b_dir.join("T01.md"), task1.to_markdown()).unwrap();

        // T02.md
        let task2 = registry::Task {
            id: "T02".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            depends_on: vec!["T01".to_string()],
            ..Default::default()
        };
        std::fs::write(b_dir.join("T02.md"), task2.to_markdown()).unwrap();

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = std::io::Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Circular dependency detected")
        );
    }

    #[tokio::test]
    async fn test_orchestrator_detect_deadlocks_error_mid_loop() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");

        struct DeadlockCorruptorExecutor {
            manifest_path: std::path::PathBuf,
        }
        impl AgentExecutor for DeadlockCorruptorExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                let mut manifest: registry::Manifest =
                    serde_json::from_str(&std::fs::read_to_string(&self.manifest_path).unwrap())
                        .unwrap();
                manifest.specifications[0].blueprints[0].tasks[0].depends_on =
                    vec!["T02".to_string()];
                let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
                t2.id = "T02".to_string();
                t2.depends_on = vec!["T01".to_string()];
                manifest.specifications[0].blueprints[0].tasks.push(t2);
                std::fs::write(
                    &self.manifest_path,
                    serde_json::to_string(&manifest).unwrap(),
                )
                .unwrap();

                let (tx_res, rx_res) = tokio::sync::oneshot::channel();
                let _ = tx_res.send(Ok(std::process::ExitStatus::from_raw(0)));
                Ok(AgentProcess {
                    stdout: None,
                    stderr: None,
                    exit_status: rx_res,
                    pgid: None,
                })
            }
        }

        let executor = DeadlockCorruptorExecutor {
            manifest_path: path.join("forge/registry/manifest.json"),
        };
        let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(res.is_err());
        assert!(
            res.unwrap_err()
                .to_string()
                .contains("Circular dependency detected")
        );
    }
}

pub mod preflight_failures {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_orchestrator_preflight_failure() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create an inconsistency: manifest points to T02 but T02.md doesn't exist
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0]
            .tasks
            .push(registry::manifest::TaskEntry {
                id: "T02".to_string(),
                title: "Missing Task".to_string(),
                status: TaskStatus::Ready,
                ..Default::default()
            });
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = std::io::Cursor::new(b"");
        let executor = MockExecutor::new(true);

        let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(res.is_err());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Registry inconsistencies detected"));
    }

    #[tokio::test]
    async fn test_orchestrator_preflight_warnings() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create an EARS warning in specification.md
        let spec_path = path.join("forge/registry/specifications/S0001/specification.md");
        let mut spec_content = fs::read_to_string(&spec_path).unwrap();
        spec_content.push_str("\n\n## 2. Functional Requirements\n- The system shall be fast.");
        fs::write(&spec_path, spec_content).unwrap();

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");
        let executor = MockExecutor::new(true);

        let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(res.is_ok());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("EARS syntax warnings detected"));
    }
}
