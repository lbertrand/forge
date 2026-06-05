use crate::registry::{Task, TaskStatus};
use anyhow::{Result, anyhow};
use std::collections::HashMap;
use std::path::PathBuf;

/// Handles validation of task dependencies during integration.
pub struct MergeDependencyService;

impl MergeDependencyService {
    /// Checks if all dependencies of a task are completed. Returns false if any are not.
    pub fn check_dependencies_completed(
        &self,
        global_id: &str,
        all_tasks: &HashMap<String, (Task, PathBuf)>,
    ) -> Result<bool> {
        let (task, _) = all_tasks
            .get(global_id)
            .ok_or_else(|| anyhow!("Task {} not found in registry", global_id))?;

        let prefix = self.get_id_prefix(global_id);

        for dep_id in &task.depends_on {
            let resolved_dep_id = self.resolve_dep_id(dep_id, prefix);

            let (dep_task, _) = all_tasks.get(&resolved_dep_id).ok_or_else(|| {
                anyhow!(
                    "Task {} depends on missing task {} (Expected: {})",
                    global_id,
                    dep_id,
                    resolved_dep_id
                )
            })?;

            if !self.is_terminal_status(&dep_task.status) {
                eprintln!(
                    "Skipping {}: dependency {} is not COMPLETED (status: {})",
                    global_id, dep_id, dep_task.status
                );
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Verifies all dependencies are completed or returns an error.
    pub fn verify_dependencies_or_abort(
        &self,
        global_id: &str,
        all_tasks: &HashMap<String, (Task, PathBuf)>,
    ) -> Result<()> {
        let (task, _) = all_tasks
            .get(global_id)
            .ok_or_else(|| anyhow!("Task {} not found in registry", global_id))?;

        let prefix = self.get_id_prefix(global_id);

        for dep_id in &task.depends_on {
            let resolved_dep_id = self.resolve_dep_id(dep_id, prefix);

            let (dep_task, _) = all_tasks.get(&resolved_dep_id).ok_or_else(|| {
                anyhow!(
                    "Task {} depends on missing task {} (Expected: {})",
                    global_id,
                    dep_id,
                    resolved_dep_id
                )
            })?;

            if !self.is_terminal_status(&dep_task.status) {
                anyhow::bail!(
                    "Dependency block: Task {} cannot be merged because dependency {} has status {}",
                    global_id,
                    resolved_dep_id,
                    dep_task.status
                );
            }
        }
        Ok(())
    }

    fn get_id_prefix<'a>(&self, global_id: &'a str) -> &'a str {
        if let Some(last_dash) = global_id.rfind('-') {
            &global_id[..=last_dash]
        } else {
            ""
        }
    }

    fn resolve_dep_id(&self, dep_id: &str, prefix: &str) -> String {
        if dep_id.chars().filter(|&c| c == '-').count() >= 2 {
            dep_id.to_string()
        } else {
            format!("{}{}", prefix, dep_id)
        }
    }

    fn is_terminal_status(&self, status: &TaskStatus) -> bool {
        matches!(status, TaskStatus::Completed | TaskStatus::Deprecated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_terminal_status() {
        let service = MergeDependencyService;
        assert!(service.is_terminal_status(&TaskStatus::Completed));
        assert!(service.is_terminal_status(&TaskStatus::Deprecated));
        assert!(!service.is_terminal_status(&TaskStatus::InProgress));
        assert!(!service.is_terminal_status(&TaskStatus::Approved));
    }

    #[test]
    fn test_resolve_dep_id() {
        let service = MergeDependencyService;
        assert_eq!(
            service.resolve_dep_id("T01", "S0001-B001-"),
            "S0001-B001-T01"
        );
        assert_eq!(
            service.resolve_dep_id("S0002-B001-T01", "S0001-B001-"),
            "S0002-B001-T01"
        );
    }
}
