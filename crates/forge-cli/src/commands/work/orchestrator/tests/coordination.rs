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
use std::sync::atomic::{AtomicUsize, Ordering};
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
            let mut manifest = registry::read_manifest(&manifest_path).unwrap();

            // Add T02 as DeadLetter
            manifest.specifications[0].blueprints[0]
                .tasks
                .push(registry::manifest::TaskEntry {
                    id: "T02".to_string(),
                    title: "T2".to_string(),
                    status: TaskStatus::DeadLetter,
                    ..Default::default()
                });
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
async fn test_orchestrator_in_flight_dead_letter_not_in_all_tasks() {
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
            let mut manifest = registry::read_manifest(&manifest_path).unwrap();

            // Add T03 as Stuck
            manifest.specifications[0].blueprints[0]
                .tasks
                .push(registry::manifest::TaskEntry {
                    id: "T03".to_string(),
                    title: "T3".to_string(),
                    status: TaskStatus::Stuck,
                    ..Default::default()
                });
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
async fn test_orchestrator_in_flight_stuck_not_in_all_tasks() {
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
            let mut manifest = registry::read_manifest(&manifest_path).unwrap();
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
async fn test_orchestrator_in_flight_escalation_file_corrupted() {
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
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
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
    assert!(output.contains("Warning: Task file disappeared or is unreadable after pre-flight"));
}

#[tokio::test]
async fn test_orchestrator_loop_shutdown_check() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let temp = tempdir().unwrap();
    let path = temp.path().to_path_buf();
    setup_test_hierarchy(&path);
    setup_test_agents(&path);
    setup_test_repo(&path);

    // Add T02 as READY
    let b_dir = path.join("forge/registry/specifications/S0001/blueprints/B001/tasks");
    let task2_md = "# T02: T2\n\n## 1. EARS REQUIREMENTS\n- R1\n";
    std::fs::write(b_dir.join("T02.md"), task2_md).unwrap();

    let manifest_path = path.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path).unwrap();
    manifest.specifications[0].blueprints[0]
        .tasks
        .push(registry::manifest::TaskEntry {
            id: "T02".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        });
    registry::write_manifest(&manifest_path, &manifest).unwrap();

    let (tx, shutdown_rx) = tokio::sync::watch::channel(false);

    struct ShutdownSequencerExecutor {
        tx: tokio::sync::watch::Sender<bool>,
        _counter: AtomicUsize,
        inner: MockExecutor,
    }
    impl AgentExecutor for ShutdownSequencerExecutor {
        async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
            let _count = self._counter.fetch_add(1, Ordering::SeqCst);

            if config.task_id == Some("T02") {
                // Send shutdown with delay
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                    let _ = tx.send(true);
                });
            }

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
                    TaskStatus::Completed,
                    Some(AgentRole::Governor),
                    config.global_id,
                    None,
                )
                .ok();
            }

            self.inner.start(config).await
        }
    }

    let executor = ShutdownSequencerExecutor {
        tx,
        _counter: AtomicUsize::new(0),
        inner: MockExecutor::new(true),
    };

    let mut buffer = Vec::new();
    // T01 takes one Y, T02 takes one Y, then loop continues to 3rd iteration
    let reader = std::io::Cursor::new(b"Y\nY\nY\nY\n");

    let result = run_with_writer_inner(&executor, path, &mut buffer, reader, shutdown_rx).await;
    assert!(result.is_ok());
}
