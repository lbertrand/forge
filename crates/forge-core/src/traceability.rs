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

    /// Returns the full Task object associated with a specific global ID (Sxxxx-Byyy-Tzz)
    pub fn get_task(&self, global_id: &str) -> Result<crate::registry::Task> {
        let parts: Vec<&str> = global_id.split('-').collect();
        if parts.len() < 3 {
            return Err(anyhow!(
                "Invalid Global Task ID format (expected Sxxxx-Byyy-Tzz): {}",
                global_id
            ));
        }
        let (spec_id, blueprint_id, task_id) = (parts[0], parts[1], parts[2]);

        let task_dir = self
            .project_root
            .join("forge/registry/specifications")
            .join(spec_id)
            .join("blueprints")
            .join(blueprint_id)
            .join("tasks");

        let task_path_md = task_dir.join(format!("{}.md", task_id));
        let task_path_json = task_dir.join(format!("{}.json", task_id));

        if task_path_md.exists() {
            read_task(&task_path_md)
        } else if task_path_json.exists() {
            read_task(&task_path_json)
        } else {
            Err(anyhow!(
                "Task definition not found for Global ID: {} at {:?}",
                global_id,
                task_dir
            ))
        }
    }

    /// Returns the list of EARS requirements associated with a specific task
    pub fn get_requirements(&self, global_id: &str) -> Result<Vec<String>> {
        let task = self.get_task(global_id)?;
        Ok(task.ears_requirements)
    }

    /// Verifies if a commit message contains a global ID that maps to requirements
    pub fn trace_commit(&self, commit_message: &str) -> Result<Vec<String>> {
        if let Some(global_id) = extract_global_id(commit_message) {
            return self.get_requirements(&global_id);
        }
        Err(anyhow!(
            "No valid Global Task ID (Sxxxx-Byyy-Tzz) found in commit message for traceability"
        ))
    }
}

/// Helper to extract a Global Task ID from a string (e.g. commit message)
pub fn extract_global_id(text: &str) -> Option<String> {
    for word in text.split(|c: char| !c.is_alphanumeric() && c != '-') {
        // Look for Sxxxx-Byyy-Tzz
        if word.starts_with('S') && word.contains("-B") && word.contains("-T") {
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
        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let task_dir = project_root
            .join("forge/registry/specifications")
            .join(spec_id)
            .join("blueprints")
            .join(bp_id)
            .join("tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            title: "Test".to_string(),
            ears_requirements: vec!["Requirement1".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.json", task_id)), &task, None).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let reqs = provider.get_requirements(&global_id).unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0], "Requirement1");
    }

    #[test]
    fn test_trace_commit_success() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let task_dir = project_root
            .join("forge/registry/specifications")
            .join(spec_id)
            .join("blueprints")
            .join(bp_id)
            .join("tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            title: "Test".to_string(),
            ears_requirements: vec!["Requirement1".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.json", task_id)), &task, None).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let reqs = provider
            .trace_commit(&format!("feat({}): add thing", global_id))
            .unwrap();
        assert_eq!(reqs[0], "Requirement1");
    }

    #[test]
    fn test_get_task_invalid_id_format() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        let result = provider.get_task("INVALID");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Invalid Global Task ID format")
        );
    }

    #[test]
    fn test_get_task_not_found() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        let result = provider.get_task("S0001-B001-T99");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[test]
    fn test_get_task_resolves_markdown() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let spec_id = "S0001";
        let bp_id = "B001";
        let task_id = "T01";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

        let task_dir = project_root
            .join("forge/registry/specifications")
            .join(spec_id)
            .join("blueprints")
            .join(bp_id)
            .join("tasks");
        std::fs::create_dir_all(&task_dir).unwrap();

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            title: "Markdown Test Task".to_string(),
            ears_requirements: vec!["MarkdownRequirement".to_string()],
            ..Default::default()
        };
        write_task(&task_dir.join(format!("{}.md", task_id)), &task, None).unwrap();

        let provider = TraceabilityProvider::new(project_root);
        let resolved_task = provider.get_task(&global_id).unwrap();
        assert_eq!(resolved_task.title, "Markdown Test Task");
        assert_eq!(
            resolved_task.ears_requirements,
            vec!["MarkdownRequirement".to_string()]
        );
    }

    #[test]
    fn test_trace_commit_no_global_id() {
        let temp = tempdir().unwrap();
        let provider = TraceabilityProvider::new(temp.path());
        let result = provider.trace_commit("fix: some bug without task id");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("No valid Global Task ID")
        );
    }

    #[test]
    fn test_extract_global_id_found() {
        let result = extract_global_id("feat(S0001-B001-T01): implement thing");
        assert_eq!(result, Some("S0001-B001-T01".to_string()));
    }

    #[test]
    fn test_extract_global_id_not_found() {
        let result = extract_global_id("fix: no task id here");
        assert!(result.is_none());
    }
}
