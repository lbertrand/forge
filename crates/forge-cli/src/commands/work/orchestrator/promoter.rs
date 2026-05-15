use super::TaskContext;
use crate::commands::work::utils::timestamp;
use anyhow::{Result, anyhow};
use forge_core::pure::graph_solver::{DependencyResolver, ResolverTask};
use forge_core::registry::{self, TaskStatus};
use std::collections::{HashMap, HashSet};
use std::io::Write;

pub struct Promoter;

impl Promoter {
    /// Identifies and promotes tasks from PENDING to READY status.
    pub fn promote_tasks<W: Write>(
        writer: &mut W,
        all_tasks: &HashMap<String, TaskContext>,
        resolver_map: &HashMap<String, ResolverTask>,
    ) -> Result<usize> {
        let promotable = DependencyResolver::identify_promotable_tasks(resolver_map);
        let promoted_count = promotable.len();

        for id in &promotable {
            let ctx = all_tasks
                .get(id)
                .ok_or_else(|| anyhow!("Task ID {} not found in all_tasks map", id))?;

            registry::transition_task(
                &ctx.path,
                TaskStatus::Pending,
                TaskStatus::Ready,
                Some(registry::AgentRole::Governor),
                Some(id),
                None,
            )?;
        }

        if promoted_count > 0 {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [SYSTEM] Promoted {} tasks to READY.",
                timestamp(),
                promoted_count
            )?;
        }

        Ok(promoted_count)
    }

    /// Detects circular dependencies in the task graph (S0003 2.4).
    pub fn detect_deadlocks(resolver_map: &HashMap<String, ResolverTask>) -> Result<()> {
        let mut visited = HashSet::new();
        let mut processing = HashSet::new();

        for id in resolver_map.keys() {
            Self::check_cycle(id, resolver_map, &mut visited, &mut processing)?;
        }

        Ok(())
    }

    fn check_cycle(
        id: &str,
        resolver_map: &HashMap<String, ResolverTask>,
        visited: &mut HashSet<String>,
        processing: &mut HashSet<String>,
    ) -> Result<()> {
        if processing.contains(id) {
            return Err(anyhow!(
                "Circular dependency detected involving task: {}",
                id
            ));
        }
        if visited.contains(id) {
            return Ok(());
        }

        processing.insert(id.to_string());

        if let Some(task) = resolver_map.get(id) {
            for dep_id in &task.depends_on {
                let resolved_id = Self::resolve_dependency(dep_id, task, resolver_map);
                if let Some(actual_id) = resolved_id {
                    Self::check_cycle(&actual_id, resolver_map, visited, processing)?;
                }
            }
        }

        processing.remove(id);
        visited.insert(id.to_string());

        Ok(())
    }

    fn resolve_dependency(
        dep_id: &str,
        task: &ResolverTask,
        all_tasks: &HashMap<String, ResolverTask>,
    ) -> Option<String> {
        if all_tasks.contains_key(dep_id) {
            return Some(dep_id.to_string());
        }
        let context_global_id = format!("{}-{}-{}", task.specification, task.blueprint, dep_id);
        if all_tasks.contains_key(&context_global_id) {
            return Some(context_global_id);
        }
        None
    }
}

#[cfg(test)]
mod tests {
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

        // Create a pulse to set status to Pending (absolute truth in RE-18)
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
}
