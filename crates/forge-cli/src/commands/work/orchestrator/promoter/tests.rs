use super::*;
use forge_core::registry::Task;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_detect_deadlocks_no_cycle() {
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
fn test_detect_deadlocks_with_cycle() {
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
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("Circular dependency"));
}

#[test]
fn test_promote_tasks() {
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
            blueprint_path: path.join("blueprint.md"),
            specification_path: path.join("specification.md"),
            vision_path: None,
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
    let count = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map).unwrap();
    assert_eq!(count, 1);

    let updated = registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, registry::TaskStatus::Ready);
}

#[test]
fn test_promote_tasks_missing_in_all_tasks() {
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
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("not found in all_tasks map")
    );
}

#[test]
fn test_check_cycle_already_visited() {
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
fn test_resolve_dependency_global_id() {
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
fn test_resolve_dependency_not_found() {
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
fn test_promote_tasks_writer_fails() {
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
            blueprint_path: path.join("blueprint.md"),
            specification_path: path.join("specification.md"),
            vision_path: None,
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
    // this will fail due to the write! macro returning the error inside `write_all`
    let result = Promoter::promote_tasks(&mut writer, &all_tasks, &resolver_map);
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("FailingWriter error")
    );
}
