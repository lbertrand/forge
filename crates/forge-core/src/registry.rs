use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};
use anyhow::Result;
use fs2::FileExt;
use std::fs::OpenOptions;
use std::io::{Read, Write, Seek, SeekFrom};
use std::sync::{Arc, Mutex, OnceLock};
use std::collections::HashMap;

fn get_thread_lock(path: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let locks = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut locks = locks.lock().unwrap();
    locks
        .entry(path.to_path_buf())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

pub struct AtomicTransaction<'a> {
    path: &'a Path,
}

impl<'a> AtomicTransaction<'a> {
    pub fn new(path: &'a Path) -> Self {
        Self { path }
    }

    pub fn execute<D, T, F>(&self, f: F) -> Result<T>
    where
        D: Serialize + DeserializeOwned,
        F: FnOnce(&mut D) -> Result<T>,
    {
        // Thread-level synchronization
        let lock = get_thread_lock(self.path);
        let _thread_lock = lock.lock().unwrap();

        // Process-level synchronization
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(self.path)?;

        file.lock_exclusive()?;

        let mut content = String::new();
        let mut f_read = &file;
        f_read.read_to_string(&mut content)?;

        let mut data: D = serde_json::from_str(&content)?;

        let result = f(&mut data)?;

        let new_content = serde_json::to_string_pretty(&data)?;
        file.set_len(0)?;
        let mut f_write = &file;
        f_write.seek(SeekFrom::Start(0))?;
        f_write.write_all(new_content.as_bytes())?;
        file.sync_all()?;

        file.unlock()?;
        Ok(result)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct SpecificationEntry {
    pub id: String,
    pub title: String,
    pub file: String,
    pub status: String,
    pub blueprint: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub project: String,
    pub version: String,
    pub status: String,
    pub specifications: Vec<SpecificationEntry>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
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

pub fn read_task(path: &Path) -> Result<Task> {
    read_json(path)
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    write_json(path, manifest)
}

pub fn write_task(path: &Path, task: &Task) -> Result<()> {
    write_json(path, task)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let content = std::fs::read_to_string(path)?;
    let value = serde_json::from_str(&content)?;
    Ok(value)
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let content = serde_json::to_string_pretty(value)?;
    std::fs::write(path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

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
}
