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

    /// Returns the list of EARS requirements associated with a specific task
    pub fn get_requirements(&self, task_id: &str) -> Result<Vec<String>> {
        let parts: Vec<&str> = task_id.split('-').collect();
        if parts.len() < 2 {
            return Err(anyhow!("Invalid Task ID format: {}", task_id));
        }
        let blueprint_id = parts[0];

        let task_path = self
            .project_root
            .join("forge/registry/blueprints")
            .join(blueprint_id)
            .join("tasks")
            .join(format!("{}.json", task_id));

        if !task_path.exists() {
            return Err(anyhow!("Task definition not found: {:?}", task_path));
        }

        let task = read_task(&task_path)?;
        Ok(task.ears_requirements)
    }

    /// Verifies if a commit message contains a task ID that maps to requirements
    pub fn trace_commit(&self, commit_message: &str) -> Result<Vec<String>> {
        for word in commit_message.split(|c: char| !c.is_alphanumeric() && c != '-') {
            if word.contains("-T") && word.len() >= 9 && self.get_requirements(word).is_ok() {
                return self.get_requirements(word);
            }
        }
        Err(anyhow!(
            "No valid Task ID found in commit message for traceability"
        ))
    }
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
            ears_requirements: vec!["Ubiquitous: The system shall work.".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.json", task_id)), &task).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let reqs = provider.get_requirements(task_id).unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0], "Ubiquitous: The system shall work.");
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
            ears_requirements: vec!["Requirement 1".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.json", task_id)), &task).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let reqs = provider.trace_commit("feat(B0001-T01): add thing").unwrap();
        assert_eq!(reqs[0], "Requirement 1");
    }

    #[test]
    fn test_trace_commit_fail() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        assert!(provider.trace_commit("chore: no task id").is_err());
    }
}

#[cfg(test)]
mod coverage_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_get_requirements_invalid_id() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        // Line 20: parts.len() < 2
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
        // Line 32: !task_path.exists()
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
