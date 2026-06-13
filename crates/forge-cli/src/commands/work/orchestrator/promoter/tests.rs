use super::*;
use forge_core::registry::Task;
use std::fs;
use tempfile::tempdir;

mod when_detecting_deadlocks {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn should_return_ok_when_no_cycle_exists() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T2".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec!["T1".to_string()],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        assert!(Promoter::detect_deadlocks(&resolver_map).is_ok());
    }

    #[test]
    fn should_fail_when_cycle_exists() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T2".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T1".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let res = Promoter::detect_deadlocks(&resolver_map);
        let err = res.unwrap_err();
        assert!(err.to_string().contains("Circular dependency"));
    }

    #[test]
    fn should_return_ok_when_visiting_already_resolved_nodes() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "A".to_string(),
            ResolverTask {
                id: "A".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["B".to_string(), "C".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "B".to_string(),
            ResolverTask {
                id: "B".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["D".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "C".to_string(),
            ResolverTask {
                id: "C".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["D".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "D".to_string(),
            ResolverTask {
                id: "D".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        assert!(Promoter::detect_deadlocks(&resolver_map).is_ok());
    }

    #[test]
    fn should_fail_when_cycle_exists_in_mixed_statuses() {
        let mut resolver_map = HashMap::new();

        // Chain: T1 -> T2 (Completed) -> OK
        resolver_map.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T2".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::Completed,
                depends_on: vec![],
                blocks: vec!["T1".to_string()],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        // Cycle: T3 -> T4 -> T3 -> Deadlock
        resolver_map.insert(
            "T3".to_string(),
            ResolverTask {
                id: "T3".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T4".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "T4".to_string(),
            ResolverTask {
                id: "T4".to_string(),
                status: TaskStatus::InProgress,
                depends_on: vec!["T3".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let res = Promoter::detect_deadlocks(&resolver_map);
        let err = res.unwrap_err();
        assert!(err.to_string().contains("Circular dependency"));
    }

    #[test]
    fn should_ignore_missing_dependencies() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["MISSING".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        assert!(Promoter::detect_deadlocks(&resolver_map).is_ok());
    }
}

mod when_resolving_dependencies {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn should_match_by_global_id() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "S1-B1-T2".to_string(),
            ResolverTask {
                id: "S1-B1-T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let task = ResolverTask {
            id: "T1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T2".to_string()],
            blocks: vec![],
            specification: "S1".to_string(),
            blueprint: "B1".to_string(),
        };

        let resolved = Promoter::resolve_dependency("T2", &task, &resolver_map);
        assert_eq!(resolved, Some("S1-B1-T2".to_string()));
    }

    #[test]
    fn should_match_directly_by_id() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "S1-B1-T2".to_string(),
            ResolverTask {
                id: "S1-B1-T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let task = ResolverTask {
            id: "T1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["S1-B1-T2".to_string()],
            blocks: vec![],
            specification: "S1".to_string(),
            blueprint: "B1".to_string(),
        };

        let resolved = Promoter::resolve_dependency("S1-B1-T2", &task, &resolver_map);
        assert_eq!(resolved, Some("S1-B1-T2".to_string()));
    }

    #[test]
    fn should_return_none_when_dependency_not_found() {
        let resolver_map = HashMap::new();

        let task = ResolverTask {
            id: "T1".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec!["T2".to_string()],
            blocks: vec![],
            specification: "S1".to_string(),
            blueprint: "B1".to_string(),
        };

        let resolved = Promoter::resolve_dependency("T2", &task, &resolver_map);
        assert_eq!(resolved, None);
    }
}

mod when_promoting_tasks {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn should_promote_pending_tasks_successfully() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let task_dir = path.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_path = task_dir.join("T1.md");

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: registry::TaskStatus::Pending,
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        let manifest = serde_json::json!({
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [{
                "id": "S1",
                "title": "Spec",
                "version": "0.1.0",
                "blueprints": [{
                    "id": "B1",
                    "title": "Blueprint",
                    "tasks": [{
                        "id": "T1",
                        "title": "Task",
                        "status": "PENDING",
                        "ears_requirements": ["req"]
                    }]
                }]
            }]
        });
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let mut pulse = forge_core::registry::pulse::TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(registry::TaskStatus::Pending),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(path, "S1-B1-T1").unwrap();

        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "S1-B1-T1".to_string(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S1".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "S1-B1-T1".to_string(),
            ResolverTask {
                id: "S1-B1-T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let mut writer = Vec::new();
        Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map).unwrap();

        let updated_status = registry::get_task_status(&task_path, "S1-B1-T1");
        assert_eq!(updated_status, registry::TaskStatus::Ready);
    }

    #[test]
    fn should_warn_when_task_context_missing() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "S1-B1-T1".to_string(),
            ResolverTask {
                id: "S1-B1-T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        let all_tasks = HashMap::new();
        let mut writer = Vec::new();
        let result = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map);
        assert!(result.is_ok());
        let output = String::from_utf8(writer).unwrap();
        assert!(output.contains("Warning: Task context missing during promotion"));
    }

    struct FailingWriter;
    impl std::io::Write for FailingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
        fn write_all(&mut self, _buf: &[u8]) -> std::io::Result<()> {
            Err(std::io::Error::other("FailingWriter error"))
        }
    }

    #[test]
    fn should_fail_when_writer_fails() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let task_dir = path.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_path = task_dir.join("T1.md");

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: registry::TaskStatus::Pending,
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let mut pulse = forge_core::registry::pulse::TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(registry::TaskStatus::Pending),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(path, "S1-B1-T1").unwrap();

        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "S1-B1-T1".to_string(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S1".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "S1-B1-T1".to_string(),
            ResolverTask {
                id: "S1-B1-T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let mut writer = FailingWriter;
        let result = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map);
        let err = result.unwrap_err();
        assert!(err.to_string().contains("FailingWriter error"));
    }

    #[test]
    fn should_not_promote_tasks_already_ready() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Ready,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        let all_tasks = HashMap::new();
        let mut writer = Vec::new();

        let count = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn should_not_promote_blocked_tasks() {
        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "T1".to_string(),
            ResolverTask {
                id: "T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T2".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "T2".to_string(),
            ResolverTask {
                id: "T2".to_string(),
                status: TaskStatus::InProgress,
                depends_on: vec![],
                blocks: vec!["T1".to_string()],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        let all_tasks = HashMap::new();
        let mut writer = Vec::new();

        let count = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn should_promote_mixed_status_tasks_appropriately() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let task_dir = path.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&task_dir).unwrap();

        let mut all_tasks = HashMap::new();
        let mut resolver_map = HashMap::new();

        // T1: PENDING, depends on T2 (COMPLETED) -> Promotable
        let t1_path = task_dir.join("T1.md");
        let t1 = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: registry::TaskStatus::Pending,
            depends_on: vec!["T2".to_string()],
            ..Default::default()
        };
        fs::write(task_dir.join("T2.md"), "# T2").unwrap();
        fs::write(task_dir.join("T5.md"), "# T5").unwrap();

        registry::write_task(&t1_path, &t1, None).unwrap();

        let manifest_path = path.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        let manifest = serde_json::json!({
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [{
                "id": "S1",
                "title": "Spec",
                "version": "0.1.0",
                "blueprints": [{
                    "id": "B1",
                    "title": "Blueprint",
                    "tasks": [
                        {
                            "id": "T1",
                            "title": "T1",
                            "status": "PENDING",
                            "ears_requirements": ["req"],
                            "depends_on": ["T2"]
                        },
                        {
                            "id": "T2",
                            "title": "T2",
                            "status": "COMPLETED",
                            "ears_requirements": ["req"]
                        },
                        {
                            "id": "T3",
                            "title": "T3",
                            "status": "READY",
                            "ears_requirements": ["req"]
                        },
                        {
                            "id": "T4",
                            "title": "T4",
                            "status": "PENDING",
                            "ears_requirements": ["req"],
                            "depends_on": ["T5"]
                        },
                        {
                            "id": "T5",
                            "title": "T5",
                            "status": "STUCK",
                            "ears_requirements": ["req"]
                        }
                    ]
                }]
            }]
        });
        fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let mut pulse = forge_core::registry::pulse::TaskPulse::default();
        let pulse_context = forge_core::registry::pulse::PulseContext {
            status: Some(registry::TaskStatus::Pending),
            ..Default::default()
        };
        pulse.context = Some(pulse_context);
        pulse.write(path, "S1-B1-T1").unwrap();

        all_tasks.insert(
            "S1-B1-T1".to_string(),
            TaskContext {
                task: t1.clone(),
                path: t1_path,
                specification_id: "S1".to_string(),
            },
        );
        resolver_map.insert(
            "S1-B1-T1".to_string(),
            ResolverTask {
                id: "S1-B1-T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["S1-B1-T2".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        // T2: COMPLETED -> Not promotable
        resolver_map.insert(
            "S1-B1-T2".to_string(),
            ResolverTask {
                id: "S1-B1-T2".to_string(),
                status: TaskStatus::Completed,
                depends_on: vec![],
                blocks: vec!["S1-B1-T1".to_string()],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        // T3: READY -> Not promotable
        resolver_map.insert(
            "S1-B1-T3".to_string(),
            ResolverTask {
                id: "S1-B1-T3".to_string(),
                status: TaskStatus::Ready,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        // T4: PENDING, depends on T5 (STUCK) -> Not promotable
        resolver_map.insert(
            "S1-B1-T4".to_string(),
            ResolverTask {
                id: "S1-B1-T4".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["S1-B1-T5".to_string()],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );
        resolver_map.insert(
            "S1-B1-T5".to_string(),
            ResolverTask {
                id: "S1-B1-T5".to_string(),
                status: TaskStatus::Stuck,
                depends_on: vec![],
                blocks: vec!["S1-B1-T4".to_string()],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        let mut writer = Vec::new();
        let count = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map).unwrap();

        // Only T1 should be promoted
        assert_eq!(count, 1);

        let updated_t1_status = registry::get_task_status(&task_dir.join("T1.md"), "S1-B1-T1");
        assert_eq!(updated_t1_status, registry::TaskStatus::Ready);
    }

    #[test]
    fn should_warn_when_task_promotion_transition_fails() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let task_dir = path.join("forge/registry/specifications/S1/blueprints/B1/tasks");
        fs::create_dir_all(&task_dir).unwrap();
        let task_path = task_dir.join("T1.md");

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            status: registry::TaskStatus::Pending,
            ..Default::default()
        };
        registry::write_task(&task_path, &task, None).unwrap();

        let mut pulse = forge_core::registry::pulse::TaskPulse::default();
        let context = forge_core::registry::pulse::PulseContext {
            status: Some(registry::TaskStatus::Pending),
            ..Default::default()
        };
        pulse.context = Some(context);
        pulse.write(path, "S1-B1-T1").unwrap();

        let mut all_tasks = HashMap::new();
        all_tasks.insert(
            "S1-B1-T1".to_string(),
            TaskContext {
                task,
                path: task_path.clone(),
                specification_id: "S1".to_string(),
            },
        );

        let mut resolver_map = HashMap::new();
        resolver_map.insert(
            "S1-B1-T1".to_string(),
            ResolverTask {
                id: "S1-B1-T1".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec![],
                blocks: vec![],
                specification: "S1".to_string(),
                blueprint: "B1".to_string(),
            },
        );

        // Delete the task file to cause transition_task to fail
        fs::remove_file(&task_path).unwrap();

        let mut writer = Vec::new();
        let result = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map);
        assert!(result.is_ok());
        let output = String::from_utf8(writer).unwrap();
        assert!(output.contains("Warning: Failed to promote task"));
    }
}
