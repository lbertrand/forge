use crate::registry::read_task;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub struct TraceabilityProvider {
    project_root: PathBuf,
}

impl TraceabilityProvider {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        Self {
            project_root: project_root.as_ref().to_path_buf(),
        }
    }

    /// Returns the full Task object associated with a specific task ID
    pub fn get_task(&self, task_id: &str) -> Result<crate::registry::Task> {
        let parts: Vec<&str> = task_id.split('-').collect();
        if parts.len() < 2 {
            return Err(anyhow!("Invalid Task ID format: {}", task_id));
        }
        let (blueprint_id, task_num) = (parts[0], parts[1]);

        let tasks_dir = self
            .project_root
            .join("forge/registry/blueprints")
            .join(blueprint_id)
            .join("tasks");
        
        let task_path_toon = tasks_dir.join(format!("{}-{}.toon", blueprint_id, task_num));
        let task_path_json = tasks_dir.join(format!("{}-{}.json", blueprint_id, task_num));

        if task_path_toon.exists() {
            read_task(&task_path_toon)
        } else if task_path_json.exists() {
            read_task(&task_path_json)
        } else {
            Err(anyhow!("Task definition not found for ID: {}", task_id))
        }
    }

    /// Returns the list of EARS requirements associated with a specific task
    pub fn get_requirements(&self, task_id: &str) -> Result<Vec<String>> {
        let task = self.get_task(task_id)?;
        Ok(task.ears_requirements)
    }

    /// Verifies if a commit message contains a task ID that maps to requirements
    pub fn trace_commit(&self, commit_message: &str) -> Result<Vec<String>> {
        if let Some(task_id) = extract_task_id(commit_message) {
            return self.get_requirements(&task_id);
        }
        Err(anyhow!(
            "No valid Task ID found in commit message for traceability"
        ))
    }
}

/// Helper to extract a Task ID from a string (e.g. commit message)
pub fn extract_task_id(text: &str) -> Option<String> {
    for word in text.split(|c: char| !c.is_alphanumeric() && c != '-') {
        if word.contains("-T") && word.len() >= 9 {
            // Validate it looks like Bxxxx-Txxx
            return Some(word.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Task, write_task};
    use tempfile::tempdir;

    #[test]
    fn test_get_requirements_success() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let task_id = "B0001-T01";
        let blueprint_id = "B0001";

        let task_dir = project_root
            .join("forge/registry/blueprints")
            .join(blueprint_id)
            .join("tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        let task = Task {
            id: task_id.to_string(),
            blueprint: blueprint_id.to_string(),
            title: "Test".to_string(),
            ears_requirements: vec!["Requirement1".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.json", task_id)), &task).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let reqs = provider.get_requirements(task_id).unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0], "Requirement1");
    }

    #[test]
    fn test_trace_commit_success() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let task_id = "B0001-T01";
        let blueprint_id = "B0001";

        let task_dir = project_root
            .join("forge/registry/blueprints")
            .join(blueprint_id)
            .join("tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        let task = Task {
            id: task_id.to_string(),
            blueprint: blueprint_id.to_string(),
            title: "Test".to_string(),
            ears_requirements: vec!["Requirement1".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.json", task_id)), &task).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let reqs = provider.trace_commit("feat(B0001-T01): add thing").unwrap();
        assert_eq!(reqs[0], "Requirement1");
    }

    #[test]
    fn test_trace_commit_fail() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        assert!(provider.trace_commit("chore: no task id").is_err());
    }

    #[test]
    fn test_get_requirements_invalid_id() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        let result = provider.get_requirements("INVALID");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Invalid Task ID format")
        );
    }

    #[test]
    fn test_get_requirements_not_found() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        let result = provider.get_requirements("B0001-T99");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Task definition not found")
        );
    }
}
