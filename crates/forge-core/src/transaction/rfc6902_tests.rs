use crate::transaction::AtomicTransaction;
use serde_json::json;
use tempfile::NamedTempFile;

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
