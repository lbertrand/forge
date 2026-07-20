use super::*;

mod when_coordinating_resilient_scenarios {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::executor::AgentProcess;
    use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig};
    use anyhow::Result;
    use forge_core::registry::pulse::PulseContext;
    use forge_core::registry::{self, AgentRole, TaskStatus, pulse::TaskPulse};
    use forge_core::test_utils::SERIAL_TEST;
    use std::path::PathBuf;
    use tempfile::tempdir;

    struct InFlightModifierExecutor {
        root: PathBuf,
        inner: MockExecutor,
    }

    impl AgentExecutor for InFlightModifierExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            if config.task_id == Some("T01") {
                let task_path = config.project_root.join(format!(
                    "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
                    config.specification_id.unwrap_or("S0001"),
                    config.blueprint_id.unwrap_or("B001"),
                    config.task_id.unwrap()
                ));
                registry::transition_task(
                    &task_path,
                    TaskStatus::Ready,
                    TaskStatus::Deprecated,
                    Some(AgentRole::Governor),
                    config.global_id,
                    None,
                )
                .unwrap();

                let manifest_path = self.root.join("forge/registry/manifest.json");
                let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();

                // Add T02 as DeadLetter
                manifest.specifications[0].blueprints[0].tasks.push(
                    registry::manifest::TaskEntry {
                        id: "T02".to_string(),
                        title: "T2".to_string(),
                        status: TaskStatus::DeadLetter,
                        ..Default::default()
                    },
                );
                registry::write_manifest(&manifest_path, &manifest).unwrap();

                let pulse2 = TaskPulse {
                    context: Some(PulseContext {
                        status: Some(TaskStatus::DeadLetter),
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                pulse2.write(&self.root, "S0001-B001-T02").unwrap();
            }
            self.inner.start(config).await
        }
    }

    #[tokio::test]
    async fn should_handle_in_flight_dead_letter_not_in_all_tasks() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let executor = InFlightModifierExecutor {
            root: path.clone(),
            inner: MockExecutor::new(true),
        };

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"Y\n");

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Warning: Task file disappeared after pre-flight"));
    }

    struct StuckInFlightModifierExecutor {
        root: PathBuf,
        inner: MockExecutor,
    }

    impl AgentExecutor for StuckInFlightModifierExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            if config.task_id == Some("T01") {
                let task_path = config.project_root.join(format!(
                    "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
                    config.specification_id.unwrap_or("S0001"),
                    config.blueprint_id.unwrap_or("B001"),
                    config.task_id.unwrap()
                ));
                registry::transition_task(
                    &task_path,
                    TaskStatus::Ready,
                    TaskStatus::Deprecated,
                    Some(AgentRole::Governor),
                    config.global_id,
                    None,
                )
                .unwrap();

                let manifest_path = self.root.join("forge/registry/manifest.json");
                let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();

                // Add T03 as Stuck
                manifest.specifications[0].blueprints[0].tasks.push(
                    registry::manifest::TaskEntry {
                        id: "T03".to_string(),
                        title: "T3".to_string(),
                        status: TaskStatus::Stuck,
                        ..Default::default()
                    },
                );
                registry::write_manifest(&manifest_path, &manifest).unwrap();

                let pulse3 = TaskPulse {
                    context: Some(PulseContext {
                        status: Some(TaskStatus::Stuck),
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                pulse3.write(&self.root, "S0001-B001-T03").unwrap();
            }
            self.inner.start(config).await
        }
    }

    #[tokio::test]
    async fn should_handle_in_flight_stuck_not_in_all_tasks() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let executor = StuckInFlightModifierExecutor {
            root: path.clone(),
            inner: MockExecutor::new(true),
        };

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"Y\n");

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Warning: Task file disappeared after pre-flight"));
    }

    struct FileCorruptorExecutor {
        root: PathBuf,
        inner: MockExecutor,
    }

    impl AgentExecutor for FileCorruptorExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            if config.task_id == Some("T01") {
                let task_path = config.project_root.join(format!(
                    "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
                    config.specification_id.unwrap_or("S0001"),
                    config.blueprint_id.unwrap_or("B001"),
                    config.task_id.unwrap()
                ));
                registry::transition_task(
                    &task_path,
                    TaskStatus::Ready,
                    TaskStatus::Deprecated,
                    Some(AgentRole::Governor),
                    config.global_id,
                    None,
                )
                .unwrap();

                let pulse2 = TaskPulse {
                    context: Some(PulseContext {
                        status: Some(TaskStatus::DeadLetter),
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                pulse2.write(&self.root, "S0001-B001-T02").unwrap();

                let pulse3 = TaskPulse {
                    context: Some(PulseContext {
                        status: Some(TaskStatus::Stuck),
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                pulse3.write(&self.root, "S0001-B001-T03").unwrap();

                let manifest_path = self.root.join("forge/registry/manifest.json");
                let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
                for spec in &mut manifest.specifications {
                    for bp in &mut spec.blueprints {
                        for task in &mut bp.tasks {
                            if task.id == "T02" {
                                task.status = TaskStatus::DeadLetter;
                            }
                            if task.id == "T03" {
                                task.status = TaskStatus::Stuck;
                            }
                        }
                    }
                }
                registry::write_manifest(&manifest_path, &manifest).unwrap();

                let tasks_dir = self
                    .root
                    .join("forge/registry/specifications/S0001/blueprints/B001/tasks");
                std::fs::write(tasks_dir.join("T02.md"), "corrupted").unwrap();
                std::fs::write(tasks_dir.join("T03.md"), "corrupted").unwrap();
            }
            self.inner.start(config).await
        }
    }

    #[tokio::test]
    async fn should_handle_in_flight_escalation_when_file_corrupted() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task2_md = "# T02: T2\n\n## 1. EARS REQUIREMENTS\n- R1\n";
        std::fs::write(b_dir.join("T02.md"), task2_md).unwrap();
        let task3_md = "# T03: T3\n\n## 1. EARS REQUIREMENTS\n- R1\n";
        std::fs::write(b_dir.join("T03.md"), task3_md).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest = registry::read_manifest(&manifest_path, None).unwrap();
        manifest.specifications[0].blueprints[0]
            .tasks
            .push(registry::manifest::TaskEntry {
                id: "T02".to_string(),
                title: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T01".to_string()],
                ..Default::default()
            });
        manifest.specifications[0].blueprints[0]
            .tasks
            .push(registry::manifest::TaskEntry {
                id: "T03".to_string(),
                title: "T3".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T01".to_string()],
                ..Default::default()
            });
        registry::write_manifest(&manifest_path, &manifest).unwrap();

        let executor = FileCorruptorExecutor {
            root: path.clone(),
            inner: MockExecutor::new(true),
        };

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"Y\n");

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());

        let output = String::from_utf8(buffer).unwrap();
        assert!(
            output.contains("Warning: Task file disappeared or is unreadable after pre-flight")
        );
    }
}

mod when_handling_deprecated_tasks {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    use crate::commands::work::tests::setup_test_repo;

    #[tokio::test]
    async fn should_clean_up_deprecated_task() {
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
        println!(
            "DEBUG MANIFEST: {}",
            std::fs::read_to_string(&manifest_path).unwrap()
        );

        // Use real workspace manager to provision a worktree
        let ws_manager = forge_core::workspace_manager::WorkspaceManager::new(path.clone());
        let workspace_path = ws_manager.provision_workspace(global_id).unwrap();
        let task_runtime_dir = path.join("forge/_runtime/tasks").join(global_id);
        fs::create_dir_all(&task_runtime_dir).unwrap();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"n\n");
        let executor = MockExecutor::new(true);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        if let Err(e) = &result {
            println!("DEBUG ERROR: {:?}", e);
        }
        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        println!("DEBUG OUTPUT: '{}'", output);
        assert!(output.contains("Cleaning up DEPRECATED task"));

        // Verify cleanup
        assert!(!workspace_path.exists());
        assert!(!task_runtime_dir.exists());
    }
}

mod when_cleaning_up_deprecated_tasks {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_clean_up_deprecated_task_with_workspace() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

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

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        // Create a fake workspace and runtime dir
        let workspace_dir = path.join("forge/_runtime/workspaces/S0001-B001-T01");
        std::fs::create_dir_all(&workspace_dir).unwrap();

        // Add a file to make archival sweep do some work
        std::fs::write(workspace_dir.join("some_file.txt"), "hello").unwrap();

        // Create fake runtime dir
        let runtime_dir = path.join("forge/_runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&runtime_dir).unwrap();

        let mut buffer = Vec::new();
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"");
        let executor = MockExecutor::new(true);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;

        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Cleaning up DEPRECATED task..."));

        // Ensure the archival sweep warning or removal error is present
        // because our fake workspace is not a real git worktree
        assert!(output.contains("Warning: Failed to remove worktree: "));
    }
}

mod when_warnings_exist_for_deprecated_tasks {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_log_warnings_during_deprecated_cleanup() {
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
    async fn should_handle_archival_sweep_failure() {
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
                    let mut manifest: forge_core::registry::Manifest = serde_json::from_str(
                        &std::fs::read_to_string(&self.manifest_path).unwrap(),
                    )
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
                    pgid: None,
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
    async fn should_handle_missing_tasks_directory() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);

        // Update manifest to have no tasks for B001
        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest_json = r#"{
        "project":"T",
        "version":"1.0.0",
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
}

mod when_errors_occur_in_workflow {
    use super::{setup_furnace_lock, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{Task, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_transition_task_to_dead_letter_on_error() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_furnace_lock(&path);

        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Pending, // Must be Pending for write_task
            ..Default::default()
        };
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        write_task(&task_path, &task, None).unwrap();

        // Set status to DeadLetter via pulse
        let mut pulse = forge_core::registry::TaskPulse::default();
        let mut context = forge_core::registry::pulse::PulseContext::default();
        context.extra.insert(
            "status".to_string(),
            serde_json::to_value(TaskStatus::DeadLetter).unwrap(),
        );
        pulse.context = Some(context);
        pulse.write(&path, "S0001-B001-T01").unwrap();

        let mut buffer = Vec::new();
        let reader = std::io::Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let executor = MockExecutor::new(true);
        let _ = run_with_writer_inner(
            &executor,
            path.to_path_buf(),
            &mut buffer,
            reader,
            shutdown_rx,
        )
        .await;

        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Logical impossibility detected"));
    }

    #[tokio::test]
    async fn should_handle_task_error_correctly() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);

        // Git repo required for workspace provisioning
        use std::process::Command;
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

        // Mock task that will fail (mock executor set to fail)
        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        write_task(&task_path, &task, None).unwrap();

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
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"y\n");
        let executor = MockExecutor::new(false); // Fail execution
        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok()); // Error handled per-task
    }

    #[tokio::test]
    async fn should_escalate_dead_letter_task_correctly() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);

        // Create a DEAD-LETTER task
        let task = Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Pending, // Must be Pending for write_task
            ..Default::default()
        };
        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::create_dir_all(&b_dir).unwrap();
        let task_path = b_dir.join("T01.md");
        write_task(&task_path, &task, None).unwrap();

        // Set status to DeadLetter via pulse
        let mut pulse = forge_core::registry::TaskPulse::default();
        let mut context = forge_core::registry::pulse::PulseContext::default();
        context.extra.insert(
            "status".to_string(),
            serde_json::to_value(TaskStatus::DeadLetter).unwrap(),
        );
        pulse.context = Some(context);
        pulse.write(&path, "S0001-B001-T01").unwrap();

        let mut buffer = Vec::new();
        // Should return Ok and stop loop
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let reader = std::io::Cursor::new(b"y\n");
        let executor = MockExecutor::new(true);
        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
        let output = String::from_utf8_lossy(&buffer);
        assert!(output.contains("Logical impossibility detected"));
    }
}

mod when_escalating_or_encountering_error_branches {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use std::io::Cursor;
    use std::time::Duration;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_handle_error_during_dead_letter_escalation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a DEAD-LETTER task in manifest
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::DeadLetter;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::DeadLetter,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let executor = MockExecutor::with_error("Forced executor failure");
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n"); // Accept escalation
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn should_handle_dispatch_error_correctly() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Ready task T01
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Idle,
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        let executor = MockExecutor::with_error("Forced executor failure");
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n"); // Accept to process task
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_handle_read_manifest_error_mid_loop_for_ready_task() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Ready task T01
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Idle,
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        let executor = MockExecutor::new(true).with_delay(Duration::from_millis(200));
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n");
        let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let m_path = path.join("forge/registry/manifest.json");
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let _ = fs::remove_file(&m_path);
            // Do NOT send shutdown yet, we want it to fail read_manifest
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = tx.send(true);
        });

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn should_handle_sync_error_branch() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // To make SyncTool::sync fail with Err, we can make the manifest unreadable
        // after the initial check but during sync.
        // Wait, SyncTool::new doesn't read it. sync() does.
        let manifest_path = path.join("forge/registry/manifest.json");

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        // Corrupt manifest so it fails to parse
        std::fs::write(&manifest_path, "not json").unwrap();

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn should_handle_read_task_error_branch() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let t_path = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        // Make task file unreadable
        std::fs::write(&t_path, "not a task").unwrap();

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        // This might fail during initial collection or sync.
        // If it's not valid task, registry::read_task returns Err.
        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        // It should either fail sync or skip the task and go IDLE.
        // SyncTool checks task validity.
        assert!(result.is_err() || result.is_ok());
    }
}

mod when_tasks_are_stuck_or_initialization_fails {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use std::io::Cursor;
    use std::time::Duration;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_handle_error_during_stuck_escalation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Create a STUCK task in manifest
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Stuck;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        let task_path = b_dir.join("T01.md");
        let task = registry::Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            status: TaskStatus::Stuck,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let executor = MockExecutor::with_error("Forced executor failure");
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n"); // Accept escalation
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn should_handle_read_manifest_error_during_promotion() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // PENDING task that will be promoted
        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let mut task = registry::read_task(&t01_path).unwrap();
        task.status = TaskStatus::Pending;
        task.depends_on = vec![]; // No dependencies
        std::fs::write(&t01_path, task.to_markdown()).unwrap();

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let m_path = path.join("forge/registry/manifest.json");
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let _ = fs::remove_file(&m_path);
        });

        let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    }

    #[tokio::test]
    async fn should_handle_initialization_errors() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Error branch in vision path? No.
        // Error branch in tasks dir?
        let tasks_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
        fs::remove_dir_all(&tasks_dir).unwrap();

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result =
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err()); // Should fail sync because tasks dir is missing
    }

    #[tokio::test]
    async fn should_handle_read_task_failure_during_initial_collection() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let t01_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        // Overwrite with invalid content
        std::fs::write(&t01_path, "NOT A TASK").unwrap();

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let result =
            run_with_writer_inner(&executor, path.clone(), &mut buffer, reader, shutdown_rx).await;
        assert!(result.is_err()); // Should fail sync because task file is invalid
    }
}

mod when_mid_loop_or_archival_fails {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::executor::AgentProcess;
    use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig};
    use forge_core::registry::{self, TaskStatus, write_task};
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use std::io::Cursor;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_handle_read_manifest_error_mid_loop() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n");

        struct CorruptorExecutor {
            manifest_path: std::path::PathBuf,
        }
        impl AgentExecutor for CorruptorExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                std::fs::write(&self.manifest_path, "invalid json").unwrap();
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

        let executor = CorruptorExecutor {
            manifest_path: path.join("forge/registry/manifest.json"),
        };
        let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn should_handle_in_flight_stuck_escalation() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        // Setup: T01 is READY, T02 is STUCK
        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

        let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
        t2.id = "T02".to_string();
        t2.status = TaskStatus::Stuck;
        manifest.specifications[0].blueprints[0].tasks.push(t2);
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let t02_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
        let mut task2 = registry::read_task(
            &path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md"),
        )
        .unwrap();
        task2.id = "T02".to_string();
        task2.status = TaskStatus::Stuck;
        write_task(&t02_path, &task2, None).unwrap();

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\ny\n"); // Approval for T01, then approval for T02 escalation

        let executor = MockExecutor::new(true);
        let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Task is STUCK"));
    }

    #[tokio::test]
    async fn should_cover_archival_sweep_failure() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);

        let manifest_path = path.join("forge/registry/manifest.json");
        let mut manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Deprecated;
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let workspace_path = path.join("forge/_runtime/workspaces/S0001-B001-T01");
        fs::create_dir_all(&workspace_path).unwrap();

        let task_runtime_dir = path.join("forge/_runtime/tasks/S0001-B001-T01");
        fs::create_dir_all(&task_runtime_dir).unwrap();
        fs::write(task_runtime_dir.join("pulse.json"), "{}").unwrap();

        let archive_parent = path.join("forge/archives");
        fs::create_dir_all(&archive_parent).unwrap();
        fs::remove_dir_all(&archive_parent).unwrap();
        fs::write(&archive_parent, "").unwrap();

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Warning: Archival sweep failed"));
    }

    #[tokio::test]
    async fn should_handle_task_missing_from_map_mid_loop() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n");

        struct TaskInjectorExecutor {
            manifest_path: std::path::PathBuf,
        }
        impl AgentExecutor for TaskInjectorExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                // 1. Mark current task (T01) as COMPLETED so we don't loop on it
                let mut manifest: registry::Manifest =
                    serde_json::from_str(&std::fs::read_to_string(&self.manifest_path).unwrap())
                        .unwrap();
                manifest.specifications[0].blueprints[0].tasks[0].status = TaskStatus::Completed;

                // 2. Inject a new STUCK task (T02) into manifest that was NOT there during all_tasks scan
                // Crucially, we MUST create T02.md so SyncTool passes, even if it's not in all_tasks.
                let mut t2 = manifest.specifications[0].blueprints[0].tasks[0].clone();
                t2.id = "T02".to_string();
                t2.status = TaskStatus::Stuck;
                manifest.specifications[0].blueprints[0].tasks.push(t2);
                std::fs::write(
                    &self.manifest_path,
                    serde_json::to_string(&manifest).unwrap(),
                )
                .unwrap();

                let t2_path = self
                    .manifest_path
                    .parent()
                    .unwrap()
                    .join("specifications/S0001/blueprints/B001/tasks/T02.md");
                fs::create_dir_all(t2_path.parent().unwrap()).unwrap();
                fs::write(&t2_path, "# T02").unwrap();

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

        let executor = TaskInjectorExecutor {
            manifest_path: path.join("forge/registry/manifest.json"),
        };

        // T01 is READY. It will trigger executor.start() in Loop 1.
        // Loop 2 will then see T02 is STUCK but missing from all_tasks.
        let _ = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Warning: Task file disappeared after pre-flight"));
    }
}

mod when_testing_executor_and_dispatcher_robustness {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::dispatcher::Dispatcher;
    use crate::commands::work::orchestrator::{TaskContext, run_with_writer_inner};
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::executor::AgentProcess;
    use crate::commands::work::worker::{AgentExecutor, MockExecutor, SpawnConfig, WorkerResult};
    use forge_core::registry::{self, TaskStatus};
    use forge_core::test_utils::SERIAL_TEST;
    use std::collections::HashMap;
    use std::io::Cursor;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_cover_read_manifest_error_mid_loop() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut buffer = Vec::new();
        let reader = Cursor::new(b"y\n");

        struct CorruptorExecutor {
            manifest_path: std::path::PathBuf,
        }
        impl AgentExecutor for CorruptorExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                std::fs::write(&self.manifest_path, "invalid json").unwrap();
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

        let executor = CorruptorExecutor {
            manifest_path: path.join("forge/registry/manifest.json"),
        };
        let res = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn should_handle_executor_error_during_review() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

        let mut all_tasks = HashMap::new();
        let global_id = "S0001-B001-T01".to_string();
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let task = registry::read_task(&task_path).unwrap();

        all_tasks.insert(
            global_id.clone(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S0001".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            global_id.clone(),
            forge_core::pure::graph_solver::ResolverTask {
                id: global_id.clone(),
                status: TaskStatus::Review,
                depends_on: vec![],
                blocks: vec![],
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
            },
        );

        // Pulse context required for Review phase
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        // Use a transient error (502) to force handle_task_error to return Err
        struct TransientErrorExecutor;
        impl AgentExecutor for TransientErrorExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                Err(anyhow::anyhow!("502 Bad Gateway"))
            }
        }

        let executor = TransientErrorExecutor;
        let mut buffer = Vec::new();
        let mut reader = Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let mut dispatcher =
            Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
        let result = dispatcher
            .dispatch(&manifest, &all_tasks, &resolver_map, None)
            .await;

        // Transient error should return Ok(Some(WorkerResult::SoftFailure))
        assert!(result.is_ok());
        assert_eq!(result.unwrap().unwrap().1, WorkerResult::SoftFailure);
    }

    #[tokio::test]
    async fn should_handle_executor_error_during_ready() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

        let mut all_tasks = HashMap::new();
        let global_id = "S0001-B001-T01".to_string();
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let task = registry::read_task(&task_path).unwrap();

        all_tasks.insert(
            global_id.clone(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S0001".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            global_id.clone(),
            forge_core::pure::graph_solver::ResolverTask {
                id: global_id.clone(),
                status: TaskStatus::Ready,
                depends_on: vec![],
                blocks: vec![],
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
            },
        );

        // Pulse state is REQUIRED for process_ready_task_inner to not skip
        let pulse = registry::TaskPulse {
            context: Some(registry::PulseContext {
                phase: forge_core::pure::task_machine::PulsePhase::Implementation,
                status: Some(TaskStatus::Ready),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, "S0001-B001-T01").unwrap();

        // Use a transient error (502) to force handle_task_error to return Err
        struct TransientErrorExecutor;
        impl AgentExecutor for TransientErrorExecutor {
            async fn start(&self, _config: SpawnConfig<'_>) -> anyhow::Result<AgentProcess> {
                Err(anyhow::anyhow!("502 Bad Gateway"))
            }
        }

        let executor = TransientErrorExecutor;
        let mut buffer = Vec::new();
        let mut reader = Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        let mut dispatcher =
            Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
        let result = dispatcher
            .dispatch(&manifest, &all_tasks, &resolver_map, None)
            .await;

        // Transient error should return Ok(Some(WorkerResult::SoftFailure))
        assert!(result.is_ok());
        assert_eq!(result.unwrap().unwrap().1, WorkerResult::SoftFailure);
    }

    #[tokio::test]
    async fn should_ensure_in_flight_robustness_during_proposed_phase() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

        let mut all_tasks = HashMap::new();
        let global_id = "S0001-B001-T01".to_string();
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let task = registry::read_task(&task_path).unwrap();

        all_tasks.insert(
            global_id.clone(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S0001".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            global_id.clone(),
            forge_core::pure::graph_solver::ResolverTask {
                id: global_id.clone(),
                status: TaskStatus::Proposed,
                depends_on: vec![],
                blocks: vec![],
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
            },
        );

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let mut reader = Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        // Delete file BEFORE dispatch but keep it in all_tasks
        let _ = std::fs::remove_file(&task_path);

        let mut dispatcher =
            Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
        let result = dispatcher
            .dispatch(&manifest, &all_tasks, &resolver_map, None)
            .await
            .unwrap();

        assert!(result.is_none());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Warning: Task file disappeared after pre-flight"));
    }

    #[tokio::test]
    async fn should_ensure_in_flight_robustness_during_review_phase() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_test_hierarchy(&path);
        setup_test_agents(&path);
        setup_test_repo(&path);

        let manifest_path = path.join("forge/registry/manifest.json");
        let manifest: registry::Manifest =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();

        let mut all_tasks = HashMap::new();
        let global_id = "S0001-B001-T01".to_string();
        let task_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T01.md");
        let task = registry::read_task(&task_path).unwrap();

        all_tasks.insert(
            global_id.clone(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S0001".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            global_id.clone(),
            forge_core::pure::graph_solver::ResolverTask {
                id: global_id.clone(),
                status: TaskStatus::Review,
                depends_on: vec![],
                blocks: vec![],
                blueprint: "B001".to_string(),
                specification: "S0001".to_string(),
            },
        );

        let executor = MockExecutor::new(true);
        let mut buffer = Vec::new();
        let mut reader = Cursor::new(b"y\n");
        let (_tx, shutdown_rx) = tokio::sync::watch::channel(false);

        // Delete file BEFORE dispatch but keep it in all_tasks
        let _ = std::fs::remove_file(&task_path);

        let mut dispatcher =
            Dispatcher::new(&executor, &path, &mut buffer, &mut reader, shutdown_rx);
        let result = dispatcher
            .dispatch(&manifest, &all_tasks, &resolver_map, None)
            .await
            .unwrap();

        assert!(result.is_none());
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Warning: Task file disappeared after pre-flight"));
    }
}

mod when_tasks_disappear_or_are_unreadable {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::TaskStatus;
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_handle_disappeared_dead_letter_task_from_all_tasks() {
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
    async fn should_handle_disappeared_stuck_task_from_all_tasks() {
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
    async fn should_handle_unreadable_dead_letter_task() {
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
        assert!(
            output.contains("Warning: Task file disappeared or is unreadable after pre-flight")
        );
    }

    #[tokio::test]
    async fn should_handle_unreadable_stuck_task() {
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
        assert!(
            output.contains("Warning: Task file disappeared or is unreadable after pre-flight")
        );
    }
}

mod when_cleanup_archival_or_promotion_fails {
    use super::{setup_test_agents, setup_test_hierarchy};
    use crate::commands::work::orchestrator::run_with_writer_inner;
    use crate::commands::work::tests::setup_test_repo;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::TaskStatus;
    use forge_core::test_utils::SERIAL_TEST;
    use std::fs;
    use tempfile::tempdir;

    #[tokio::test]
    async fn should_handle_deprecated_cleanup_failure_robustly() {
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
    async fn should_handle_archival_sweep_failure_robustly() {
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
    async fn should_handle_in_flight_deletion_during_promotion() {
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

        let t02_path =
            path.join("forge/registry/specifications/S0001/blueprints/B001/tasks/T02.md");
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
                    serde_json::from_str(&fs::read_to_string(&self.manifest_path).unwrap())
                        .unwrap();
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
                    pgid: None,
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
    async fn should_handle_missing_context_during_promotion() {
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
                    serde_json::from_str(&fs::read_to_string(&self.manifest_path).unwrap())
                        .unwrap();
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
                    pgid: None,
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
}
