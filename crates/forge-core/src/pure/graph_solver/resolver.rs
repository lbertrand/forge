use crate::pure::task_machine::TaskStatus;
use std::collections::{HashMap, HashSet};

pub struct DependencyResolver;

impl DependencyResolver {
    /// Identifies tasks that should be promoted from PENDING to READY.
    /// Returns a list of task IDs that satisfy all their dependencies.
    pub fn identify_promotable_tasks(
        all_tasks: &HashMap<String, crate::registry::Task>,
    ) -> Vec<String> {
        let mut promotable = Vec::new();

        for (id, task) in all_tasks {
            if task.status != TaskStatus::Pending {
                continue;
            }

            let mut deps_satisfied = true;
            for dep_id in &task.depends_on {
                if let Some(dep_task) = all_tasks.get(dep_id) {
                    if dep_task.status != TaskStatus::Completed
                        && dep_task.status != TaskStatus::Deprecated
                    {
                        deps_satisfied = false;
                        break;
                    }
                } else {
                    // Dependency missing from current task set, cannot promote
                    deps_satisfied = false;
                    break;
                }
            }

            if deps_satisfied {
                promotable.push(id.clone());
            }
        }

        promotable.sort();
        promotable
    }

    pub fn sort_tasks_for_execution(
        task_ids: &[String],
        all_tasks: &HashMap<String, crate::registry::Task>,
    ) -> Vec<String> {
        Self::sort_tasks_for_execution_with_schedule(task_ids, all_tasks, &None)
    }

    pub fn sort_tasks_for_execution_with_schedule(
        task_ids: &[String],
        all_tasks: &HashMap<String, crate::registry::Task>,
        schedule: &Option<Vec<String>>,
    ) -> Vec<String> {
        let mut sorted = Vec::new();
        let mut visited = HashSet::new();
        let mut processing = HashSet::new();

        // Sort input IDs to ensure deterministic processing order for independent nodes
        let mut target_ids = task_ids.to_vec();

        // Use the production schedule to determine base sorting order
        if let Some(schedule) = schedule {
            target_ids.sort_by(|a, b| {
                let spec_a = Self::extract_spec_id(a);
                let spec_b = Self::extract_spec_id(b);

                let pos_a = schedule
                    .iter()
                    .position(|s| s == &spec_a)
                    .unwrap_or(usize::MAX);
                let pos_b = schedule
                    .iter()
                    .position(|s| s == &spec_b)
                    .unwrap_or(usize::MAX);

                if pos_a != pos_b {
                    pos_a.cmp(&pos_b)
                } else {
                    a.cmp(b)
                }
            });
        } else {
            target_ids.sort();
        }

        for id in &target_ids {
            let _ = Self::visit(
                id,
                all_tasks,
                &target_ids,
                &mut sorted,
                &mut visited,
                &mut processing,
            );
        }

        sorted
    }

    pub(crate) fn extract_spec_id(task_id: &str) -> String {
        // Task IDs follow "Bxxxx-Tyy" or "Bxxxx-Tyyy" pattern.
        // Blueprints often share IDs with Specs (e.g., S0001 <-> B0001).
        // For the purpose of the schedule, we assume Bxxxx -> Sxxxx mapping.
        if let Some(hyphen_pos) = task_id.find('-') {
            let blueprint_part = &task_id[..hyphen_pos];
            if let Some(stripped) = blueprint_part.strip_prefix('B') {
                return "S".to_string() + stripped;
            }
            return blueprint_part.to_string();
        }
        task_id.to_string()
    }

    fn visit(
        id: &str,
        all_tasks: &HashMap<String, crate::registry::Task>,
        target_ids: &[String],
        sorted: &mut Vec<String>,
        visited: &mut HashSet<String>,
        processing: &mut HashSet<String>,
    ) -> Result<(), String> {
        if processing.contains(id) {
            return Err(format!("Cycle detected: {}", id));
        }
        if visited.contains(id) {
            return Ok(());
        }

        processing.insert(id.to_string());

        if let Some(task) = all_tasks.get(id) {
            for dep_id in &task.depends_on {
                Self::visit(dep_id, all_tasks, target_ids, sorted, visited, processing)?;
            }
        }

        processing.remove(id);
        visited.insert(id.to_string());

        if target_ids.contains(&id.to_string()) {
            sorted.push(id.to_string());
        }

        Ok(())
    }
}
