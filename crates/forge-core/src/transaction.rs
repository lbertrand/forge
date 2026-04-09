use crate::validator::SchemaValidator;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use fs2::FileExt;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) fn get_thread_lock(path: &Path) -> Arc<Mutex<()>> {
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
    validator: Option<(SchemaValidator, String)>,
}

impl<'a> AtomicTransaction<'a> {
    pub fn new(path: &'a Path) -> Self {
        let mut tx = Self {
            path,
            validator: None,
        };

        // Automatic discovery of validator and entity type (RE-31)
        if let Some(entity_type) = SchemaValidator::get_entity_type_for_path(path)
            && let Some(forge_root) = WorkspaceManager::find_forge_root_from(path)
        {
            let validator = SchemaValidator::for_root(forge_root);
            if validator.has_schema(&entity_type) {
                tx.validator = Some((validator, entity_type));
            }
        }

        tx
    }

    pub fn with_validation(mut self, validator: &SchemaValidator, entity_type: &str) -> Self {
        self.validator = Some((
            SchemaValidator::new(validator.schema_dir()),
            entity_type.to_string(),
        ));
        self
    }

    pub fn execute<D, T, F>(&self, f: F) -> Result<T>
    where
        D: Serialize + DeserializeOwned + Default,
        F: FnOnce(&mut D) -> Result<T>,
    {
        let json_path = self.path.with_extension("json");

        let actual_path = if json_path.exists() {
            json_path
        } else {
            self.path.to_path_buf()
        };

        // Thread-level synchronization using the JSON path as the canonical lock key
        let lock = get_thread_lock(&self.path.with_extension("json"));
        let _guard = lock.lock().unwrap();

        // Process-level synchronization
        #[allow(clippy::suspicious_open_options)]
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&actual_path)?;

        file.lock_exclusive()?;

        let mut content = String::new();
        let mut f_read = &file;
        f_read.read_to_string(&mut content)?;

        let mut data: D = if content.trim().is_empty() {
            D::default()
        } else {
            serde_json::from_str(&content)?
        };

        let result = f(&mut data)?;

        // Validation Gate (RE-31)
        if let Some((validator, entity_type)) = &self.validator {
            let json_value = serde_json::to_value(&data)?;
            validator.validate(entity_type, &json_value)?;
        }

        file.set_len(0)?;
        let mut f_write = &file;
        f_write.seek(SeekFrom::Start(0))?;
        serde_json::to_writer_pretty(&mut f_write, &data)?;
        writeln!(&mut f_write)?;
        file.sync_all()?;

        file.unlock()?;
        Ok(result)
    }

    pub fn execute_patch(&self, patch: HashMap<String, serde_json::Value>) -> Result<()> {
        let json_path = self.path.with_extension("json");

        let actual_path = if json_path.exists() {
            json_path
        } else {
            self.path.to_path_buf()
        };

        // Thread-level synchronization using the JSON path as the canonical lock key
        let lock = get_thread_lock(&self.path.with_extension("json"));
        let _guard = lock.lock().unwrap();

        // Process-level synchronization
        #[allow(clippy::suspicious_open_options)]
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&actual_path)?;

        file.lock_exclusive()?;

        let mut content = String::new();
        let mut f_read = &file;
        f_read.read_to_string(&mut content)?;

        let mut data: serde_json::Value = if content.trim().is_empty() {
            serde_json::Value::Object(serde_json::Map::new())
        } else {
            serde_json::from_str(&content)?
        };

        if !data.is_object() {
            return Err(anyhow::anyhow!("File is not a JSON object: {:?}", actual_path));
        }

        for (path, value) in patch {
            Self::apply_nested_patch(&mut data, &path, value)?;
        }

        // Validation Gate (RE-31)
        if let Some((validator, entity_type)) = &self.validator {
            validator.validate(entity_type, &data)?;
        }

        file.set_len(0)?;
        let mut f_write = &file;
        f_write.seek(SeekFrom::Start(0))?;
        serde_json::to_writer_pretty(&mut f_write, &data)?;
        writeln!(&mut f_write)?;
        file.sync_all()?;

        file.unlock()?;
        Ok(())
    }

    fn apply_nested_patch(
        data: &mut serde_json::Value,
        path: &str,
        value: serde_json::Value,
    ) -> Result<()> {
        let parts: Vec<&str> = path.split('.').collect();
        let mut current = data;

        for (i, part) in parts.iter().enumerate() {
            if i == parts.len() - 1 {
                // Last component: must be an object where we can insert/replace
                let obj = current
                    .as_object_mut()
                    .ok_or_else(|| anyhow::anyhow!("field_not_found: {}", path))?;

                if !obj.contains_key(*part) {
                    return Err(anyhow::anyhow!("field_not_found: {}", path));
                }
                obj.insert(part.to_string(), value);
                return Ok(());
            } else {
                // Intermediate component: must exist and be an object
                current = current
                    .get_mut(*part)
                    .ok_or_else(|| anyhow::anyhow!("field_not_found: {}", path))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use serde_json::json;
    use tempfile::NamedTempFile;

    #[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
    struct TestData {
        name: String,
    }

    #[test]
    fn test_atomic_transaction_success() {
        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        tx.execute(|d: &mut TestData| {
            d.name = "updated".to_string();
            Ok(())
        })
        .unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(updated.name, "updated");
    }

    #[test]
    fn test_atomic_transaction_concurrent() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let path = file.path().to_path_buf();
        let barrier = Arc::new(Barrier::new(2));
        let b1 = barrier.clone();
        let b2 = barrier.clone();

        let p1 = path.clone();
        let handle = thread::spawn(move || {
            let tx = AtomicTransaction::new(&p1);
            tx.execute(|m: &mut TestData| {
                m.name = "Thread 1".to_string();
                b1.wait(); // Wait for thread 2 to reach the lock
                std::thread::sleep(std::time::Duration::from_millis(50));
                Ok(())
            })
            .unwrap();
        });

        b2.wait(); // Wait for thread 1 to have the lock
        let tx = AtomicTransaction::new(&path);
        // This should block until thread 1 is done
        tx.execute(|m: &mut TestData| {
            assert_eq!(m.name, "Thread 1");
            m.name = "Thread 2".to_string();
            Ok(())
        })
        .unwrap();

        handle.join().unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let final_data: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data.name, "Thread 2");
    }

    #[test]
    fn test_atomic_transaction_closure_error() {
        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let result: Result<()> = tx.execute(|m: &mut TestData| {
            m.name = "Should not be saved".to_string();
            Err(anyhow::anyhow!("Closure failed"))
        });

        assert!(result.is_err());
        let content = std::fs::read_to_string(file.path()).unwrap();
        let final_data: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data.name, "initial");
    }

    #[test]
    fn test_atomic_transaction_process_locking() {
        use std::fs::OpenOptions;
        use std::sync::{Arc, Barrier};
        use std::thread;

        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let path = file.path().to_path_buf();
        let barrier = Arc::new(Barrier::new(2));
        let b1 = barrier.clone();
        let b2 = barrier.clone();

        let p1 = path.clone();
        let handle = thread::spawn(move || {
            // Bypass the thread-level lock by opening the file directly
            let f = OpenOptions::new().read(true).write(true).open(&p1).unwrap();
            f.lock_exclusive().unwrap();

            b1.wait(); // Signal that we have the file lock
            std::thread::sleep(std::time::Duration::from_millis(100));
            // Data shouldn't have changed yet
            f.unlock().unwrap();
        });

        b2.wait(); // Wait for thread 1 to have the file lock

        let tx = AtomicTransaction::new(&path);
        // This should block until thread 1 releases the file lock
        tx.execute(|m: &mut TestData| {
            m.name = "Updated by process lock test".to_string();
            Ok(())
        })
        .unwrap();

        handle.join().unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let final_data: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data.name, "Updated by process lock test");
    }

    #[test]
    fn test_atomic_transaction_corrupt_json() {
        let file = NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "INVALID JSON").unwrap();

        let tx = AtomicTransaction::new(file.path());
        let result = tx.execute(|_: &mut TestData| Ok(()));
        assert!(result.is_err());
    }

    #[test]
    fn test_atomic_transaction_empty_file() {
        let file = NamedTempFile::new().unwrap();
        // File is empty

        let tx = AtomicTransaction::new(file.path());
        tx.execute(|d: &mut TestData| {
            d.name = "from empty".to_string();
            Ok(())
        })
        .unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        assert!(content.contains("from empty"));
    }

    #[test]
    fn test_atomic_transaction_patch_success() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "name": "initial",
            "count": 10
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("name".to_string(), json!("updated"));

        tx.execute_patch(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["name"], "updated");
        assert_eq!(updated["count"], 10);
    }

    #[test]
    fn test_atomic_transaction_patch_non_existent_field() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "name": "initial"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("missing".to_string(), json!("oops"));

        let result = tx.execute_patch(patch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("field_not_found"));

        let content = std::fs::read_to_string(file.path()).unwrap();
        let current: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(current["name"], "initial");
        assert!(current.get("missing").is_none());
    }

    #[test]
    fn test_atomic_transaction_patch_nested_success() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "name": "initial",
            "context": {
                "status": "DRAFT",
                "count": 1
            }
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("context.status".to_string(), json!("READY"));

        tx.execute_patch(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["context"]["status"], "READY");
        assert_eq!(updated["context"]["count"], 1); // sibling preserved
    }

    #[test]
    fn test_atomic_transaction_patch_nested_deep_success() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "a": {
                "b": {
                    "c": 1
                }
            }
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("a.b.c".to_string(), json!(2));

        tx.execute_patch(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["a"]["b"]["c"], 2);
    }

    #[test]
    fn test_atomic_transaction_patch_nested_intermediate_not_object() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "a": 1
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("a.b".to_string(), json!(2));

        let result = tx.execute_patch(patch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("field_not_found"));
    }

    #[test]
    fn test_atomic_transaction_patch_nested_missing_intermediate() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "a": {}
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("a.b.c".to_string(), json!(2));

        let result = tx.execute_patch(patch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("field_not_found"));
    }

    #[test]
    fn test_atomic_transaction_patch_validation_failure() {
        use tempfile::tempdir;
        let temp = tempdir().unwrap();
        let schema_dir = temp.path().to_path_buf();
        let schema = serde_json::json!({
            "type": "object",
            "required": ["name"],
            "properties": {
                "name": { "type": "string", "minLength": 5 }
            }
        });
        std::fs::write(schema_dir.join("test.json"), schema.to_string()).unwrap();
        let validator = SchemaValidator::new(&schema_dir);

        let file = temp.path().join("data.json");
        let data = json!({
            "name": "initial"
        });
        std::fs::write(&file, serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(&file).with_validation(&validator, "test");
        let mut patch = HashMap::new();
        patch.insert("name".to_string(), json!("bad")); // Too short

        let result = tx.execute_patch(patch);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Validation failed")
        );

        let content = std::fs::read_to_string(&file).unwrap();
        let final_data: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data["name"], "initial");
    }

    #[test]
    fn test_atomic_transaction_patch_type_mismatch_validation() {
        use tempfile::tempdir;
        let temp = tempdir().unwrap();
        let schema_dir = temp.path().to_path_buf();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "count": { "type": "integer" }
            }
        });
        std::fs::write(schema_dir.join("test.json"), schema.to_string()).unwrap();
        let validator = SchemaValidator::new(&schema_dir);

        let file = temp.path().join("data.json");
        let data = json!({
            "count": 10
        });
        std::fs::write(&file, serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(&file).with_validation(&validator, "test");
        let mut patch = HashMap::new();
        patch.insert("count".to_string(), json!("not an integer"));

        let result = tx.execute_patch(patch);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Validation failed")
        );

        let content = std::fs::read_to_string(&file).unwrap();
        let final_data: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data["count"], 10);
    }

    #[test]
    fn test_atomic_transaction_patch_non_object() {
        let file = NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "123").unwrap(); // Not an object

        let tx = AtomicTransaction::new(file.path());
        let mut patch = HashMap::new();
        patch.insert("name".to_string(), json!("updated"));

        let result = tx.execute_patch(patch);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("File is not a JSON object")
        );
    }

    #[test]
    fn test_atomic_transaction_validation_failure() {
        use tempfile::tempdir;
        let temp = tempdir().unwrap();
        let schema_dir = temp.path().to_path_buf();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "minLength": 5 }
            }
        });
        std::fs::write(schema_dir.join("test.json"), schema.to_string()).unwrap();
        let validator = SchemaValidator::new(&schema_dir);

        let file = temp.path().join("data.json");
        let tx = AtomicTransaction::new(&file).with_validation(&validator, "test");

        let result = tx.execute(|d: &mut TestData| {
            d.name = "bad".to_string(); // Too short
            Ok(())
        });

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Validation failed")
        );
    }
}
