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
            let ctx = match all_tasks.get(id) {
                Some(ctx) => ctx,
                None => {
                    writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task context missing during promotion.",
                        timestamp(),
                        id
                    )?;
                    continue;
                }
            };

            if let Err(e) = registry::transition_task(
                &ctx.path,
                TaskStatus::Pending,
                TaskStatus::Ready,
                Some(registry::AgentRole::Governor),
                Some(id),
                None,
            ) {
                writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Warning: Failed to promote task: {}",
                    timestamp(),
                    id,
                    e
                )?;
                continue;
            }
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
mod tests;
