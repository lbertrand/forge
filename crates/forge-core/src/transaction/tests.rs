use super::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tempfile::NamedTempFile;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
struct TestData {
    name: String,
}

impl RegistryData for TestData {}

mod when_executing_atomic_transactions {
    use super::*;

    #[test]
    fn should_successfully_update_and_persist_data() {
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
    fn should_synchronize_concurrent_threads() {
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
    fn should_rollback_data_changes_on_closure_error() {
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
    fn should_acquire_process_level_exclusive_locks() {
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
    fn should_fail_on_corrupt_json() {
        let file = NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "INVALID JSON").unwrap();

        let tx = AtomicTransaction::new(file.path());
        let result = tx.execute(|_: &mut TestData| Ok(()));
        assert!(result.is_err());
    }

    #[test]
    fn should_initialize_default_state_when_file_is_empty() {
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
    fn should_fail_validation_when_data_violates_schema() {
        use crate::validator::SchemaValidator;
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

mod when_applying_patches {
    use super::*;
    use crate::validator::SchemaValidator;

    #[test]
    fn should_successfully_apply_top_level_patch() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "name": "initial",
            "count": 10
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!({"name": "updated"});

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["name"], "updated");
        assert_eq!(updated["count"], 10);
    }

    #[test]
    fn should_create_non_existent_fields_on_patch() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "name": "initial"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!({"missing": "new_field"});

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let current: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(current["name"], "initial");
        assert_eq!(current["missing"], "new_field");
    }

    #[test]
    fn should_apply_nested_patch_preserving_sibling_fields() {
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
        let patch = json!({"context.status": "READY"});

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["context"]["status"], "READY");
        assert_eq!(updated["context"]["count"], 1); // sibling preserved
    }

    #[test]
    fn should_apply_deeply_nested_patch_successfully() {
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
        let patch = json!({"a.b.c": 2});

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["a"]["b"]["c"], 2);
    }

    #[test]
    fn should_fail_patch_when_intermediate_path_is_not_an_object() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "a": 1
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!({"a.b": 2});

        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("field_not_found"));
    }

    #[test]
    fn should_create_missing_intermediate_objects_when_patching() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "a": {}
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!({"a.b.c": 2});

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["a"]["b"]["c"], 2);
    }

    #[test]
    fn should_auto_vivify_missing_intermediate_objects() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({});
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!({"a.b.c": 2});

        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(result.is_ok(), "Error: {:?}", result.err());

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["a"]["b"]["c"], 2);
    }

    #[test]
    fn should_fail_validation_when_patched_data_violates_schema() {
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
        let patch = json!({"name": "bad"}); // Too short

        let result = tx.execute_patch::<serde_json::Value>(patch);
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
    fn should_fail_validation_on_type_mismatched_patch_values() {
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
        let patch = json!({"count": "not an integer"});

        let result = tx.execute_patch::<serde_json::Value>(patch);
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
    fn should_fail_patch_if_underlying_data_is_not_a_json_object() {
        let file = NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "123").unwrap(); // Not an object

        let tx = AtomicTransaction::new(file.path());
        let patch = json!({"name": "updated"});

        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Data is not a JSON object")
        );
    }

    #[test]
    fn should_fail_patch_when_parent_of_last_component_is_not_an_object() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "a": [1, 2, 3]
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        // "a" is an array, not an object — trying to set "a.key" should fail
        let patch = json!({"a.key": "value"});

        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("field_not_found"));
    }

    #[test]
    fn should_auto_vivify_and_append_to_deep_array_in_rfc6902_patches() {
        let file = NamedTempFile::new().unwrap();
        let tx = AtomicTransaction::new(file.path());

        // Initial state: empty object (AtomicTransaction defaults to empty if file empty)
        let patch = json!([
            { "op": "add", "path": "/memory/lessons/-", "value": "lesson 1" },
            { "op": "add", "path": "/memory/lessons/-", "value": "lesson 2" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch)
            .expect("Patch should succeed");

        // Read back and verify
        let content = std::fs::read_to_string(file.path()).unwrap();
        let data: serde_json::Value = serde_json::from_str(&content).unwrap();

        assert_eq!(data["memory"]["lessons"][0], "lesson 1");
        assert_eq!(data["memory"]["lessons"][1], "lesson 2");
    }

    #[test]
    fn should_auto_vivify_mixed_nested_structure() {
        let file = NamedTempFile::new().unwrap();
        let tx = AtomicTransaction::new(file.path());

        // Patch that creates deep objects and arrays simultaneously
        let patch = json!([
            { "op": "add", "path": "/context/stats/daily/0", "value": {"count": 1} }
        ]);

        tx.execute_patch::<serde_json::Value>(patch)
            .expect("Patch should succeed");

        // Read back and verify
        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["context"]["stats"]["daily"][0]["count"], 1);
    }

    #[test]
    fn should_allow_unknown_fields_under_lax_validation_for_special_entities() {
        use tempfile::tempdir;
        let temp = tempdir().unwrap();
        let schema_dir = temp.path().to_path_buf();

        // Write a schema for "pulse" that PROHIBITS additional properties
        let schema = serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "context": { "type": "object" }
            }
        });
        std::fs::write(schema_dir.join("pulse.json"), schema.to_string()).unwrap();
        let validator = SchemaValidator::new(&schema_dir);

        let file = temp.path().join("data_pulse.json");
        let data = json!({
            "context": {}
        });
        std::fs::write(&file, serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(&file).with_validation(&validator, "pulse");

        // Adding an unknown field
        let patch = json!({"unknown_field": "some_value"});

        // This SHOULD succeed because AtomicTransaction should use validate_lax for "pulse"
        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(
            result.is_ok(),
            "Lax validation should have allowed unknown_field for pulse. Entity: pulse, Error: {:?}",
            result.err()
        );

        let content = std::fs::read_to_string(&file).unwrap();
        let final_data: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data["unknown_field"], "some_value");
    }
}

mod when_applying_rfc6902_json_patches {
    use super::*;

    #[test]
    fn should_add_element_to_array() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "items": ["a", "b"]
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "add", "path": "/items/-", "value": "c" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["items"], json!(["a", "b", "c"]));
    }

    #[test]
    fn should_remove_element_from_array() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "items": ["a", "b", "c"]
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "remove", "path": "/items/1" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["items"], json!(["a", "c"]));
    }

    #[test]
    fn should_replace_value_at_path() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "status": "READY"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "replace", "path": "/status", "value": "IN_PROGRESS" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["status"], "IN_PROGRESS");
    }

    #[test]
    fn should_move_value_from_source_to_target_path() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "source": "value",
            "target": null
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "move", "from": "/source", "path": "/target" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["target"], "value");
        assert!(updated.get("source").is_none());
    }

    #[test]
    fn should_copy_value_from_source_to_target_path() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "source": "value"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "copy", "from": "/source", "path": "/target" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["source"], "value");
        assert_eq!(updated["target"], "value");
    }

    #[test]
    fn should_succeed_test_operation_and_apply_remaining_patch() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "status": "READY"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "test", "path": "/status", "value": "READY" },
            { "op": "replace", "path": "/status", "value": "IN_PROGRESS" }
        ]);

        tx.execute_patch::<serde_json::Value>(patch).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(updated["status"], "IN_PROGRESS");
    }

    #[test]
    fn should_fail_test_operation_and_leave_file_unchanged() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "status": "READY"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "test", "path": "/status", "value": "WRONG" },
            { "op": "replace", "path": "/status", "value": "IN_PROGRESS" }
        ]);

        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(result.is_err());

        // File should remain unchanged
        let content = std::fs::read_to_string(file.path()).unwrap();
        let current: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(current["status"], "READY");
    }

    #[test]
    fn should_fail_when_patch_specifies_invalid_path() {
        let file = NamedTempFile::new().unwrap();
        let data = json!({
            "status": "READY"
        });
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let patch = json!([
            { "op": "replace", "path": "/non_existent", "value": "VAL" }
        ]);

        let result = tx.execute_patch::<serde_json::Value>(patch);
        assert!(result.is_err());

        // File should remain unchanged
        let content = std::fs::read_to_string(file.path()).unwrap();
        let current: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(current["status"], "READY");
    }
}
