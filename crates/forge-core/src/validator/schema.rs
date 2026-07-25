use anyhow::{Result, anyhow};
use jsonschema::Validator;
use once_cell::sync::Lazy;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static VALIDATOR_CACHE: Lazy<Mutex<HashMap<String, &'static Validator>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

pub struct SchemaValidator {
    schema_dir: PathBuf,
}

impl SchemaValidator {
    pub fn new<P: AsRef<Path>>(schema_dir: P) -> Self {
        Self {
            schema_dir: schema_dir.as_ref().to_path_buf(),
        }
    }

    pub fn schema_dir(&self) -> &Path {
        &self.schema_dir
    }

    pub fn for_root<P: AsRef<Path>>(project_root: P) -> Self {
        Self::new(project_root.as_ref().join("forge/assets/schemas"))
    }

    pub fn get_entity_type_for_path(path: &Path) -> Option<String> {
        let filename = path.file_name()?.to_str()?;

        if filename == "manifest.json" {
            return Some("manifest".to_string());
        }

        let path_str = path.to_str()?;

        if path_str.contains("_runtime/pulses/") || path_str.contains("_runtime/tasks/") {
            if filename.ends_with("-crisis.json") || filename == "crisis.json" {
                return Some("crisis".to_string());
            } else if filename.ends_with(".json") || filename == "pulse.json" {
                return Some("pulse".to_string());
            }
        }

        None
    }

    pub fn has_schema(&self, entity_type: &str) -> bool {
        self.schema_dir
            .join(format!("{}.json", entity_type))
            .exists()
    }

    fn get_validator(&self, entity_type: &str) -> Result<&'static Validator> {
        let mut cache = VALIDATOR_CACHE.lock().unwrap();
        let cache_key = format!("{}:{}", self.schema_dir.display(), entity_type);

        if let Some(validator) = cache.get(&cache_key) {
            return Ok(*validator);
        }

        let schema_path = self.schema_dir.join(format!("{}.json", entity_type));
        let schema_str = if schema_path.exists() {
            std::fs::read_to_string(&schema_path)?
        } else {
            crate::assets::AssetManager::get_schema(entity_type)
                .ok_or_else(|| anyhow!("Schema file not found: {:?}", schema_path))?
        };
        let schema_json: Value = serde_json::from_str(&schema_str)?;

        // To make the validator 'static, we must leak the schema JSON.
        // This is acceptable because there are only a handful of schemas (Task, Manifest, Pulse, Crisis).
        let leaked_schema: &'static Value = Box::leak(Box::new(schema_json));
        let validator = Validator::new(leaked_schema)
            .map_err(|e| anyhow!("Failed to compile schema for {}: {}", entity_type, e))?;

        let leaked_validator: &'static Validator = Box::leak(Box::new(validator));
        cache.insert(cache_key, leaked_validator);

        Ok(leaked_validator)
    }

    pub fn validate(&self, entity_type: &str, data: &Value) -> Result<()> {
        let validator = self.get_validator(entity_type)?;

        let mut errors = validator.iter_errors(data).peekable();
        if errors.peek().is_some() {
            let mut message = format!("Validation failed for {}:", entity_type);
            for error in errors {
                message.push_str(&format!("\n- {}", error));
            }
            return Err(anyhow!(message));
        }

        Ok(())
    }

    pub fn validate_lax(&self, entity_type: &str, data: &Value) -> Result<()> {
        let validator = self.get_validator(entity_type)?;

        let mut errors = validator
            .iter_errors(data)
            .filter(|e| {
                !matches!(
                    e.kind(),
                    jsonschema::error::ValidationErrorKind::AdditionalProperties { .. }
                )
            })
            .peekable();

        if errors.peek().is_some() {
            let mut message = format!("Lax validation failed for {}:", entity_type);
            for error in errors {
                message.push_str(&format!("\n- {}", error));
            }
            return Err(anyhow!(message));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    mod when_validating_json_schemas {
        use super::*;

        #[test]
        fn should_fail_validation_when_required_properties_are_missing() {
            let temp = tempdir().unwrap();
            let schema_dir = temp.path();

            // Write a simple schema for Task
            let task_schema = json!({
                "type": "object",
                "required": ["id", "title"],
                "properties": {
                    "id": { "type": "string" },
                    "title": { "type": "string" }
                }
            });
            std::fs::write(schema_dir.join("task.json"), task_schema.to_string()).unwrap();

            let validator = SchemaValidator::new(schema_dir);

            // Invalid data: missing 'title'
            let invalid_task = json!({
                "id": "T01"
            });

            let result = validator.validate("task", &invalid_task);
            assert!(result.is_err());
            let err = result.unwrap_err().to_string();
            eprintln!("Actual error: {}", err);
            assert!(err.contains("\"title\" is a required property"));
        }

        #[test]
        fn should_accumulate_multiple_validation_errors() {
            let temp = tempdir().unwrap();
            let schema_dir = temp.path();

            let schema = json!({
                "type": "object",
                "required": ["id", "title"],
                "properties": {
                    "id": { "type": "integer" },
                    "title": { "type": "string", "minLength": 5 }
                }
            });
            std::fs::write(schema_dir.join("test.json"), schema.to_string()).unwrap();

            let validator = SchemaValidator::new(schema_dir);

            let invalid_data = json!({
                "id": "not an integer",
                "title": "bad"
            });

            let result = validator.validate("test", &invalid_data);
            assert!(result.is_err());
            let err = result.unwrap_err().to_string();
            eprintln!("Multiple errors: {}", err);
            // We want both errors to be present
            assert!(err.contains("\"not an integer\" is not of type \"integer\""));
            assert!(err.contains("\"bad\" is shorter than 5 characters"));
        }

        #[test]
        fn should_enforce_schema_version_property() {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .parent()
                .unwrap();
            let validator = SchemaValidator::for_root(root);

            // 1. Manifest without schema_version should FAIL
            let manifest_no_version = json!({
                "project": "Test",
                "version": "1.0.0",
                "specifications": []
            });
            let result = validator.validate("manifest", &manifest_no_version);
            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("\"schema_version\" is a required property")
            );

            // 2. FindingLogEntry with schema_version should PASS
            let finding_with_version = json!({
                "ts": 123,
                "agent": "SMITH",
                "type": "CHECKPOINT",
                "details": "test",
                "schema_version": 1
            });
            assert!(
                validator.validate("finding", &finding_with_version).is_ok(),
                "FindingLogEntry with schema_version should now pass"
            );
        }

        #[test]
        fn should_fallback_to_embedded_schema_when_file_is_missing() {
            let temp = tempdir().unwrap();
            let empty_dir = temp.path();

            // Do not write anything to empty_dir. File is missing.
            let validator = SchemaValidator::new(empty_dir);

            let valid_manifest = json!({
                "project": "Forge",
                "version": "1.0.0",
                "schema_version": 1,
                "production_schedule": [],
                "config": {
                    "gates": {},
                    "modularity": {
                        "max_file_lines": 500,
                        "max_test_file_lines": 1000
                    },
                    "stack": {
                        "name": "Rust Stack",
                        "dependencies": []
                    },
                    "purity": {
                        "pure_directories": [],
                        "forbidden_patterns": [],
                        "extensions": []
                    }
                },
                "specifications": []
            });

            assert!(validator.validate("manifest", &valid_manifest).is_ok());
        }
    }
}
