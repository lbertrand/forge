use crate::registry::migration::get_migration_engine;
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

pub trait RegistryData: Serialize + DeserializeOwned + Default {
    fn default_value() -> serde_json::Value {
        serde_json::to_value(Self::default()).unwrap_or(serde_json::Value::Null)
    }
}

impl RegistryData for serde_json::Value {
    fn default_value() -> serde_json::Value {
        serde_json::json!({})
    }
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
        D: RegistryData,
        F: FnOnce(&mut D) -> Result<T>,
    {
        let json_path = self.path.with_extension("json");

        let actual_path = if json_path.exists() {
            json_path
        } else {
            self.path.to_path_buf()
        };

        // Thread-level synchronization using the path as the canonical lock key
        let lock = get_thread_lock(&actual_path);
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
            let value: serde_json::Value = serde_json::from_str(&content)?;
            let engine = get_migration_engine();
            let migrated_value = engine.migrate(value)?;
            serde_json::from_value(migrated_value)?
        };

        let result = f(&mut data)?;

        // Ensure schema_version is set to the current version on write
        let mut json_value = serde_json::to_value(&data)?;
        if let Some(obj) = json_value.as_object_mut() {
            obj.insert(
                "schema_version".to_string(),
                serde_json::json!(crate::registry::migration::CURRENT_SCHEMA_VERSION),
            );
        }
        data = serde_json::from_value(json_value.clone())?;

        // Validation Gate (RE-31)
        if let Some((validator, entity_type)) = &self.validator {
            if entity_type == "pulse" || entity_type == "crisis" {
                validator.validate_lax(entity_type, &json_value)?;
            } else {
                validator.validate(entity_type, &json_value)?;
            }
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

    pub fn execute_patch<D>(&self, patch: serde_json::Value) -> Result<D>
    where
        D: RegistryData,
    {
        let json_path = self.path.with_extension("json");

        let actual_path = if json_path.exists() {
            json_path
        } else {
            self.path.to_path_buf()
        };

        // Thread-level synchronization using the path as the canonical lock key
        let lock = get_thread_lock(&actual_path);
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

        let mut data_val: serde_json::Value = if content.trim().is_empty() {
            D::default_value()
        } else {
            let value: serde_json::Value = serde_json::from_str(&content)?;
            let engine = get_migration_engine();
            engine.migrate(value)?
        };

        if !data_val.is_object() {
            return Err(anyhow::anyhow!(
                "Data is not a JSON object: {:?}",
                actual_path
            ));
        }

        if let Some(arr) = patch.as_array() {
            // RFC 6902: array of operations (e.g., [{"op": "add", "path": "/...", "value": "..."}])
            for op in arr {
                if let Some(path) = op.get("path").and_then(|p| p.as_str()) {
                    let op_type = op.get("op").and_then(|o| o.as_str()).unwrap_or("");
                    if op_type == "add" || op_type == "replace" {
                        Self::auto_vivify(&mut data_val, path);
                    }
                }
            }
            let patch_obj: json_patch::Patch =
                serde_json::from_value(serde_json::Value::Array(arr.clone()))?;
            json_patch::patch(&mut data_val, &patch_obj)?;
        } else if let Some(obj) = patch.as_object() {
            // Backward compatibility: field-level patch (e.g., {"context.status": "READY"})
            for (path, value) in obj {
                Self::apply_nested_patch(&mut data_val, path, value.clone())?;
            }
        } else {
            return Err(anyhow::anyhow!(
                "Patch must be an object (legacy field-level) or an array (RFC 6902)"
            ));
        }

        // Ensure schema_version is set to the current version on patch save
        if let Some(obj) = data_val.as_object_mut() {
            obj.insert(
                "schema_version".to_string(),
                serde_json::json!(crate::registry::migration::CURRENT_SCHEMA_VERSION),
            );
        }

        // Validation Gate (RE-31) - MUST happen before deserialization to T to catch schema violations early
        if let Some((validator, entity_type)) = &self.validator {
            if entity_type == "pulse" || entity_type == "crisis" {
                validator.validate_lax(entity_type, &data_val)?;
            } else {
                validator.validate(entity_type, &data_val)?;
            }
        }

        // Convert back to D to verify consistency
        let data: D = serde_json::from_value(data_val.clone())?;

        file.set_len(0)?;
        let mut f_write = &file;
        f_write.seek(SeekFrom::Start(0))?;

        serde_json::to_writer_pretty(&mut f_write, &data_val)?;
        writeln!(&mut f_write)?;

        file.sync_all()?;

        file.unlock()?;
        Ok(data)
    }

    fn auto_vivify(data: &mut serde_json::Value, path: &str) {
        let mut current = data;
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return;
        }

        for i in 0..parts.len() - 1 {
            let part = parts[i];
            let next_part = parts[i + 1];

            if current.is_object() {
                if current.get(part).is_none() {
                    let is_next_array_index =
                        next_part == "-" || next_part.parse::<usize>().is_ok();
                    if is_next_array_index {
                        current
                            .as_object_mut()
                            .unwrap()
                            .insert(part.to_string(), serde_json::json!([]));
                    } else {
                        current
                            .as_object_mut()
                            .unwrap()
                            .insert(part.to_string(), serde_json::json!({}));
                    }
                }
                current = current.get_mut(part).unwrap();
            } else if current.is_array() {
                if let Ok(idx) = part.parse::<usize>() {
                    if let Some(val) = current.get_mut(idx) {
                        current = val;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    pub fn apply_nested_patch(
        data: &mut serde_json::Value,
        path: &str,
        value: serde_json::Value,
    ) -> Result<()> {
        let parts: Vec<&str> = path.split('.').collect();
        let mut current = data;

        for (i, part) in parts.iter().enumerate() {
            if i == parts.len() - 1 {
                // Last component: must be an object where we can insert/replace
                let obj = current.as_object_mut().ok_or_else(|| {
                    anyhow::anyhow!("field_not_found: parent of {} is not an object", path)
                })?;

                // We allow inserting new fields if they don't exist,
                // because they will be validated against the schema anyway.
                obj.insert(part.to_string(), value);
                return Ok(());
            } else {
                // Intermediate component: must be an object, create if missing
                if current.get(*part).is_none() {
                    current
                        .as_object_mut()
                        .ok_or_else(|| {
                            anyhow::anyhow!(
                                "field_not_found: intermediate component {} of {} is not an object",
                                part,
                                path
                            )
                        })?
                        .insert(part.to_string(), serde_json::json!({}));
                }

                current = current.get_mut(*part).ok_or_else(|| {
                    anyhow::anyhow!(
                        "field_not_found: intermediate component {} of {} not found after creation",
                        part,
                        path
                    )
                })?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
