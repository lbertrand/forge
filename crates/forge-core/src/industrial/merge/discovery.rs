use crate::registry::{self, Task};
use anyhow::{Result, anyhow};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Handles discovery and collection of all tasks in the registry.
pub struct MergeDiscoveryService {
    root_dir: PathBuf,
}

impl MergeDiscoveryService {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    /// Recursively collects all tasks from the manifest into a flat map keyed by Global ID.
    pub fn collect_all_tasks(
        &self,
        manifest: &registry::Manifest,
    ) -> Result<HashMap<String, (Task, PathBuf)>> {
        let mut all_tasks = HashMap::new();
        for spec in &manifest.specifications {
            self.collect_spec_tasks(spec, &mut all_tasks)?;
        }
        Ok(all_tasks)
    }

    fn collect_spec_tasks(
        &self,
        spec: &registry::SpecificationEntry,
        all_tasks: &mut HashMap<String, (Task, PathBuf)>,
    ) -> Result<()> {
        let spec_dir = self
            .root_dir
            .join("forge/registry/specifications")
            .join(&spec.id);
        for bp_entry in &spec.blueprints {
            self.collect_blueprint_tasks(&spec.id, bp_entry, &spec_dir, all_tasks)?;
        }
        Ok(())
    }

    fn collect_blueprint_tasks(
        &self,
        spec_id: &str,
        bp_entry: &registry::BlueprintEntry,
        spec_dir: &Path,
        all_tasks: &mut HashMap<String, (Task, PathBuf)>,
    ) -> Result<()> {
        let bp_dir = spec_dir.join("blueprints").join(&bp_entry.id);
        let tasks_dir = bp_dir.join("tasks");

        if !tasks_dir.is_dir() {
            return Ok(());
        }

        for entry in std::fs::read_dir(tasks_dir)? {
            let entry = entry?;
            let path = entry.path();
            if self.is_task_file(&path) {
                let task = registry::read_task(&path)
                    .map_err(|e| anyhow!("Critical: Failed to read task at {:?}: {}", path, e))?;
                let task_id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                let global_id = format!("{}-{}-{}", spec_id, bp_entry.id, task_id);
                all_tasks.insert(global_id, (task, path));
            }
        }
        Ok(())
    }

    fn is_task_file(&self, path: &Path) -> bool {
        let ext = path.extension().and_then(|s| s.to_str());
        path.is_file() && (ext == Some("json") || ext == Some("md"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Manifest;
    use tempfile::tempdir;

    #[test]
    fn test_collect_all_tasks_empty() {
        let dir = tempdir().unwrap();
        let service = MergeDiscoveryService::new(dir.path().to_path_buf());
        let manifest = Manifest {
            specifications: vec![],
            ..Default::default()
        };
        let tasks = service.collect_all_tasks(&manifest).unwrap();
        assert!(tasks.is_empty());
    }

    #[test]
    fn test_is_task_file() {
        let dir = tempdir().unwrap();
        let service = MergeDiscoveryService::new(dir.path().to_path_buf());

        let json_path = dir.path().join("task.json");
        std::fs::write(&json_path, "{}").unwrap();
        let md_path = dir.path().join("task.md");
        std::fs::write(&md_path, "# Task").unwrap();
        let txt_path = dir.path().join("task.txt");
        std::fs::write(&txt_path, "text").unwrap();
        let nested_dir = dir.path().join("tasks");
        std::fs::create_dir(&nested_dir).unwrap();

        assert!(service.is_task_file(&json_path));
        assert!(service.is_task_file(&md_path));
        assert!(!service.is_task_file(&txt_path));
        assert!(!service.is_task_file(&nested_dir));
    }
}
