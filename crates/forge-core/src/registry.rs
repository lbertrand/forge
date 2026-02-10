use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path};
use anyhow::Result;
use std::io::{Read};
use crate::transaction::{AtomicTransaction, get_thread_lock};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct SpecificationEntry {
    pub id: String,
    pub title: String,
    pub file: String,
    #[serde(default, skip_serializing)]
    pub status: String,
    pub blueprint: Option<String>,
}

impl SpecificationEntry {
    pub fn compute_status(&self, project_root: &Path) -> Result<String> {
        if let Some(blueprint_id) = &self.blueprint {
            let blueprint_path = project_root
                .join("forge/registry/blueprints")
                .join(blueprint_id)
                .join("manifest.json");
            if blueprint_path.exists() {
                let blueprint = read_blueprint(&blueprint_path)?;
                return blueprint.compute_status(&blueprint_path);
            }
        }
        // Fallback to "DRAFT" if no blueprint, or keep existing if it was loaded (though it should be skipped)
        if self.status.is_empty() {
            Ok("DRAFT".to_string())
        } else {
            Ok(self.status.clone())
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Manifest {
    pub project: String,
    pub version: String,
    #[serde(default, skip_serializing)]
    pub status: String,
    pub specifications: Vec<SpecificationEntry>,
}

impl Manifest {
    pub fn compute_status(&self, project_root: &Path) -> Result<String> {
        let mut statuses = Vec::new();
        for spec in &self.specifications {
            statuses.push(spec.compute_status(project_root)?);
        }

        if statuses.is_empty() {
            return Ok("PENDING".to_string());
        }

        let all_completed = statuses.iter().all(|s| s == "COMPLETED");
        let all_pending = statuses.iter().all(|s| s == "PENDING" || s == "DRAFT");

        if all_completed {
            Ok("COMPLETED".to_string())
        } else if all_pending {
            Ok("PENDING".to_string())
        } else {
            Ok("IMPLEMENTATION".to_string())
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Blueprint {
    pub id: String,
    pub title: String,
    pub specification: String,
    #[serde(default, skip_serializing)]
    pub status: String,
    #[serde(default, skip_serializing)]
    pub tasks: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Task {
    pub id: String,
    pub blueprint: String,
    pub title: String,
    pub status: String,
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
    pub ears_requirements: Vec<String>,
}

impl Blueprint {
    pub fn compute_status(&self, path: &Path) -> Result<String> {
        let mut tasks = Vec::new();
        if let Some(parent) = path.parent() {
            let tasks_dir = parent.join("tasks");
            if tasks_dir.is_dir() {
                for entry in std::fs::read_dir(tasks_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_file()
                        && path.extension().and_then(|s| s.to_str()) == Some("json")
                    {
                        if let Ok(task) = read_json::<Task>(&path) {
                            tasks.push(task);
                        } else {
                            // If task cannot be read, we treat it as an incomplete task
                            // by pushing a dummy task that is not COMPLETED
                            tasks.push(Task {
                                status: "MISSING".to_string(),
                                ..Default::default()
                            });
                        }
                    }
                }
            }
        }

        if tasks.is_empty() {
            return Ok("PENDING".to_string());
        }

        let all_completed = tasks.iter().all(|t| t.status == "COMPLETED");
        let all_pending = tasks.iter().all(|t| t.status == "PENDING");

        if all_completed {
            Ok("COMPLETED".to_string())
        } else if all_pending {
            Ok("PENDING".to_string())
        } else {
            Ok("IN_PROGRESS".to_string())
        }
    }
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    read_json(path)
}

pub fn read_blueprint(path: &Path) -> Result<Blueprint> {
    let mut blueprint: Blueprint = read_json(path)?;
    
    // Dynamically discover tasks
    if let Some(parent) = path.parent() {
        let tasks_dir = parent.join("tasks");
        if tasks_dir.is_dir() {
            let mut tasks = Vec::new();
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file()
                    && path.extension().and_then(|s| s.to_str()) == Some("json")
                    && let Some(file_stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    tasks.push(file_stem.to_string());
                }
            }
            tasks.sort();
            blueprint.tasks = tasks;
        }
    }
    
    Ok(blueprint)
}

pub fn read_task(path: &Path) -> Result<Task> {
    read_json(path)
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|m: &mut Manifest| {
        *m = manifest.clone();
        Ok(())
    })
}

pub fn write_blueprint(path: &Path, blueprint: &Blueprint) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|b: &mut Blueprint| {
        *b = blueprint.clone();
        Ok(())
    })
}

pub fn write_task(path: &Path, task: &Task) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|t: &mut Task| {
        *t = task.clone();
        Ok(())
    })
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let lock = get_thread_lock(path);
    let _guard = lock.lock().unwrap();

    let mut file = std::fs::File::open(path)?;
    file.lock_shared()?;
    
    let mut content = String::new();
    file.read_to_string(&mut content)?;
    let value = serde_json::from_str(&content)?;
    
    file.unlock()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_blueprint_serialization_excludes_status() {
        let file = NamedTempFile::new().unwrap();
        let blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            status: "APPROVED".to_string(),
            tasks: vec!["B0001-T01".to_string()],
        };

        write_blueprint(file.path(), &blueprint).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        assert!(!content.contains("\"status\""));
        assert!(!content.contains("\"tasks\""));
    }

    #[test]
    fn test_dynamic_task_discovery() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let manifest_path = blueprint_dir.join("manifest.json");
        let manifest_content = r#"{
            "id": "B0001",
            "title": "Test Blueprint",
            "specification": "S0001"
        }"#;
        std::fs::write(&manifest_path, manifest_content).unwrap();

        std::fs::write(tasks_dir.join("B0001-T01.json"), "{}").unwrap();
        std::fs::write(tasks_dir.join("B0001-T02.json"), "{}").unwrap();
        std::fs::write(tasks_dir.join("not-a-task.txt"), "{}").unwrap();

        let blueprint = read_blueprint(&manifest_path).unwrap();
        
        assert!(blueprint.tasks.contains(&"B0001-T01".to_string()));
        assert!(blueprint.tasks.contains(&"B0001-T02".to_string()));
        assert_eq!(blueprint.tasks.len(), 2);
    }

    #[test]
    fn test_blueprint_status_computation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            ..Default::default()
        };

        // All tasks PENDING -> PENDING
        let t1 = Task { id: "T1".to_string(), status: "PENDING".to_string(), ..Default::default() };
        let t2 = Task { id: "T2".to_string(), status: "PENDING".to_string(), ..Default::default() };
        std::fs::write(tasks_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();
        std::fs::write(tasks_dir.join("T2.json"), serde_json::to_string(&t2).unwrap()).unwrap();
        
        let manifest_path = blueprint_dir.join("manifest.json");
        assert_eq!(blueprint.compute_status(&manifest_path).unwrap(), "PENDING");

        // Some COMPLETED -> IN_PROGRESS
        let t1_done = Task { id: "T1".to_string(), status: "COMPLETED".to_string(), ..Default::default() };
        std::fs::write(tasks_dir.join("T1.json"), serde_json::to_string(&t1_done).unwrap()).unwrap();
        assert_eq!(blueprint.compute_status(&manifest_path).unwrap(), "IN_PROGRESS");

        // All COMPLETED -> COMPLETED
        let t2_done = Task { id: "T2".to_string(), status: "COMPLETED".to_string(), ..Default::default() };
        std::fs::write(tasks_dir.join("T2.json"), serde_json::to_string(&t2_done).unwrap()).unwrap();
        assert_eq!(blueprint.compute_status(&manifest_path).unwrap(), "COMPLETED");
    }

    #[test]
    fn test_manifest_status_computation() {
        let sandbox = crate::sandbox::Sandbox::new();
        let project_root = sandbox.path();

        let blueprint_id = "B0001";
        let blueprint_dir = project_root.join("forge/registry/blueprints").join(blueprint_id);
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let blueprint_manifest_path = blueprint_dir.join("manifest.json");
        let blueprint_json = serde_json::json!({
            "id": blueprint_id,
            "title": "Test",
            "specification": "S0001"
        });
        std::fs::write(&blueprint_manifest_path, blueprint_json.to_string()).unwrap();

        let t1 = Task { id: "T1".to_string(), status: "COMPLETED".to_string(), ..Default::default() };
        std::fs::write(tasks_dir.join("T1.json"), serde_json::to_string(&t1).unwrap()).unwrap();

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![
                SpecificationEntry {
                    id: "S0001".to_string(),
                    title: "Test Spec".to_string(),
                    file: "forge/specifications/S0001.md".to_string(),
                    blueprint: Some(blueprint_id.to_string()),
                    ..Default::default()
                }
            ],
            ..Default::default()
        };

        assert_eq!(manifest.compute_status(project_root.as_path()).unwrap(), "COMPLETED");

        // Add a pending spec
        let mut manifest2 = manifest.clone();
        manifest2.specifications.push(SpecificationEntry {
            id: "S0002".to_string(),
            title: "DRAFT Spec".to_string(),
            file: "S0002.md".to_string(),
            blueprint: None,
            ..Default::default()
        });

        assert_eq!(manifest2.compute_status(project_root.as_path()).unwrap(), "IMPLEMENTATION");
    }

    #[test]
    fn test_read_manifest_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Test Spec",
                    "file": "forge/specifications/S0001.md",
                    "blueprint": "B0001"
                }
            ]
        }"#;
        file.write_all(content.as_bytes()).unwrap();

        let manifest = read_manifest(file.path()).unwrap();
        assert_eq!(manifest.project, "Forge");
        assert_eq!(manifest.specifications.len(), 1);
        assert_eq!(manifest.specifications[0].id, "S0001");
    }

    #[test]
    fn test_read_task_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "id": "B0001-T01",
            "blueprint": "B0001",
            "title": "Test Task",
            "status": "PENDING",
            "depends_on": [],
            "blocks": ["B0001-T02"],
            "ears_requirements": ["The system shall work."]
        }"#;
        file.write_all(content.as_bytes()).unwrap();

        let task = read_task(file.path()).unwrap();
        assert_eq!(task.id, "B0001-T01");
        assert_eq!(task.blueprint, "B0001");
        assert_eq!(task.status, "PENDING");
        assert_eq!(task.blocks, vec!["B0001-T02"]);
    }

    #[test]
    fn test_read_manifest_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "project": "Forge", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_manifest(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_task_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "id": "B0001-T01", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_task(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_write_manifest_success() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Test Spec".to_string(),
                file: "forge/specifications/S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };

        write_manifest(file.path(), &manifest).unwrap();

        let read_back = read_manifest(file.path()).unwrap();
        assert_eq!(manifest, read_back);
    }

    #[test]
    fn test_write_task_success() {
        let file = NamedTempFile::new().unwrap();
        let task = Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: "PENDING".to_string(),
            depends_on: vec![],
            blocks: vec!["B0001-T02".to_string()],
            ears_requirements: vec!["The system shall work.".to_string()],
        };

        write_task(file.path(), &task).unwrap();

        let read_back = read_task(file.path()).unwrap();
        assert_eq!(task, read_back);
    }

    #[test]
    fn test_read_write_blueprint_success() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();
        
        let task_file = tasks_dir.join("B0001-T01.json");
        std::fs::write(task_file, "{}").unwrap();

        let manifest_path = blueprint_dir.join("manifest.json");
        let mut blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            ..Default::default()
        };

        write_blueprint(&manifest_path, &blueprint).unwrap();

        let read_back = read_blueprint(&manifest_path).unwrap();
        blueprint.tasks = vec!["B0001-T01".to_string()];
        assert_eq!(blueprint, read_back);
    }

    #[test]
    fn test_read_blueprint_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "id": "B0001", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_blueprint(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_non_existent_file() {
        let path = Path::new("non_existent_file.json");
        let result = read_manifest(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_to_invalid_path() {
        let path = Path::new("/non_existent_dir/file.json");
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: "IMPLEMENTATION".to_string(),
            specifications: vec![],
        };
        let result = write_manifest(path, &manifest);
        assert!(result.is_err());
    }

    #[test]
    fn test_atomic_transaction_success() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: "IMPLEMENTATION".to_string(),
            specifications: vec![],
        };
        write_manifest(file.path(), &manifest).unwrap();

        let tx = AtomicTransaction::new(file.path());
        tx.execute(|m: &mut Manifest| {
            m.project = "Updated".to_string();
            Ok(())
        }).unwrap();

        let read_back = read_manifest(file.path()).unwrap();
        assert_eq!(read_back.project, "Updated");
    }

    #[test]
    fn test_atomic_transaction_concurrent() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: "IMPLEMENTATION".to_string(),
            specifications: vec![],
        };
        write_manifest(file.path(), &manifest).unwrap();

        let path = file.path().to_path_buf();
        let barrier = Arc::new(Barrier::new(2));
        let b1 = barrier.clone();
        let b2 = barrier.clone();

        let p1 = path.clone();
        let handle = thread::spawn(move || {
            let tx = AtomicTransaction::new(&p1);
            tx.execute(|m: &mut Manifest| {
                m.project = "Thread 1".to_string();
                b1.wait(); // Wait for thread 2 to reach the lock
                std::thread::sleep(std::time::Duration::from_millis(50));
                Ok(())
            }).unwrap();
        });

        b2.wait(); // Wait for thread 1 to have the lock
        let tx = AtomicTransaction::new(&path);
        // This should block until thread 1 is done
        tx.execute(|m: &mut Manifest| {
            assert_eq!(m.project, "Thread 1");
            m.project = "Thread 2".to_string();
            Ok(())
        }).unwrap();

        handle.join().unwrap();

        let final_manifest = read_manifest(file.path()).unwrap();
        assert_eq!(final_manifest.project, "Thread 2");
    }

    #[test]
    fn test_specification_entry_compute_status_fallback() {
        let sandbox = crate::sandbox::Sandbox::new();
        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "T".to_string(),
            file: "F".to_string(),
            status: "EXISTING".to_string(),
            blueprint: None,
        };
        // If status is NOT empty and no blueprint, it returns the status
        assert_eq!(spec.compute_status(sandbox.path().as_path()).unwrap(), "EXISTING");
    }

    #[test]
    fn test_manifest_status_computation_empty() {
        let sandbox = crate::sandbox::Sandbox::new();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![],
            ..Default::default()
        };
        assert_eq!(manifest.compute_status(sandbox.path().as_path()).unwrap(), "PENDING");
    }

    #[test]
    fn test_manifest_status_computation_all_pending() {
        let sandbox = crate::sandbox::Sandbox::new();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    status: "PENDING".to_string(),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    status: "DRAFT".to_string(),
                    ..Default::default()
                }
            ],
            ..Default::default()
        };
        assert_eq!(manifest.compute_status(sandbox.path().as_path()).unwrap(), "PENDING");
    }

    #[test]
    fn test_blueprint_status_computation_invalid_task() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        std::fs::write(tasks_dir.join("invalid.json"), "{ invalid json }").unwrap();

        let blueprint = Blueprint {
            id: "B1".to_string(),
            ..Default::default()
        };
        let manifest_path = blueprint_dir.join("manifest.json");
        // Invalid task should lead to "IN_PROGRESS" because one task is "MISSING" (not COMPLETED)
        assert_eq!(blueprint.compute_status(&manifest_path).unwrap(), "IN_PROGRESS");
    }

    #[test]
    fn test_blueprint_status_computation_no_tasks() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint = Blueprint { id: "B1".to_string(), ..Default::default() };
        let manifest_path = temp_dir.path().join("manifest.json");
        assert_eq!(blueprint.compute_status(&manifest_path).unwrap(), "PENDING");
    }
}
