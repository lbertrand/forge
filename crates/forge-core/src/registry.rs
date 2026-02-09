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
    pub status: String,
    pub blueprint: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Manifest {
    pub project: String,
    pub version: String,
    pub status: String,
    pub specifications: Vec<SpecificationEntry>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Blueprint {
    pub id: String,
    pub title: String,
    pub specification: String,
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
    fn test_blueprint_serialization_excludes_tasks() {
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
            "specification": "S0001",
            "status": "APPROVED"
        }"#;
        std::fs::write(&manifest_path, manifest_content).unwrap();

        std::fs::write(tasks_dir.join("B0001-T01.json"), "{}").unwrap();
        std::fs::write(tasks_dir.join("B0001-T02.json"), "{}").unwrap();
        std::fs::write(tasks_dir.join("not-a-task.txt"), "{}").unwrap();

        let blueprint = read_blueprint(&manifest_path).unwrap();
        
        // This will fail because tasks is currently required in JSON and not dynamically discovered
        assert!(blueprint.tasks.contains(&"B0001-T01".to_string()));
        assert!(blueprint.tasks.contains(&"B0001-T02".to_string()));
        assert_eq!(blueprint.tasks.len(), 2);
    }

    #[test]
    fn test_read_manifest_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "status": "IMPLEMENTATION",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Test Spec",
                    "file": "forge/specifications/S0001.md",
                    "status": "APPROVED",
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
            status: "IMPLEMENTATION".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Test Spec".to_string(),
                file: "forge/specifications/S0001.md".to_string(),
                status: "APPROVED".to_string(),
                blueprint: Some("B0001".to_string()),
            }],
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
        let blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            status: "APPROVED".to_string(),
            tasks: vec!["B0001-T01".to_string()],
        };

        write_blueprint(&manifest_path, &blueprint).unwrap();

        let read_back = read_blueprint(&manifest_path).unwrap();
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
    fn test_atomic_transaction_closure_error() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: "IMPLEMENTATION".to_string(),
            specifications: vec![],
        };
        write_manifest(file.path(), &manifest).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let result: Result<()> = tx.execute(|m: &mut Manifest| {
            m.project = "Should not be saved".to_string();
            Err(anyhow::anyhow!("Closure failed"))
        });

        assert!(result.is_err());
        let read_back = read_manifest(file.path()).unwrap();
        assert_eq!(read_back.project, "Forge"); // Should not have changed
    }
}
