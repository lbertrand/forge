use super::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tempfile::NamedTempFile;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
struct TestData {
    name: String,
}

impl RegistryData for TestData {}

// =========================================================================
// AtomicTransaction Lifecycle & Concurrency
// =========================================================================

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

// =========================================================================
// Nested Path Patching (Auto-Vivification & Lax Validation)
// =========================================================================

#[test]
fn test_atomic_transaction_patch_success() {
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
fn test_atomic_transaction_patch_non_existent_field_success() {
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
    let patch = json!({"context.status": "READY"});

    tx.execute_patch::<serde_json::Value>(patch).unwrap();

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
    let patch = json!({"a.b.c": 2});

    tx.execute_patch::<serde_json::Value>(patch).unwrap();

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
    let patch = json!({"a.b": 2});

    let result = tx.execute_patch::<serde_json::Value>(patch);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("field_not_found"));
}

#[test]
fn test_atomic_transaction_patch_nested_missing_intermediate_success() {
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
fn test_atomic_transaction_patch_nested_create_missing_intermediate() {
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
fn test_atomic_transaction_patch_non_object() {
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
fn test_atomic_transaction_patch_last_component_not_object() {
    // Tests the error path where the last component's parent is not an object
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
fn test_auto_vivify_rfc6902_deep_array_append() {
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
fn test_auto_vivify_mixed_nested_structure() {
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
fn test_atomic_transaction_patch_lax_validation() {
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

// =========================================================================
// RFC 6902 JSON Patch Operations
// =========================================================================

#[test]
fn test_rfc6902_add_operation() {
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
fn test_rfc6902_remove_operation() {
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
fn test_rfc6902_replace_operation() {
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
fn test_rfc6902_move_operation() {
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
fn test_rfc6902_copy_operation() {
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
fn test_rfc6902_test_operation_success() {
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
fn test_rfc6902_test_operation_failure() {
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
fn test_rfc6902_invalid_path_failure() {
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
