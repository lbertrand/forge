use super::merge_engine::*;
use json_patch::PatchOperation;
use serde_json::{Value, json};

#[test]
fn test_simple_append_tasks() {
    let base = json!({
        "specifications": [
            {
                "id": "S0001",
                "blueprints": [
                    {
                        "id": "B001",
                        "tasks": []
                    }
                ]
            }
        ]
    });

    let local = json!({
        "specifications": [
            {
                "id": "S0001",
                "blueprints": [
                    {
                        "id": "B001",
                        "tasks": [{"id": "T01"}]
                    }
                ]
            }
        ]
    });

    let remote = json!({
        "specifications": [
            {
                "id": "S0001",
                "blueprints": [
                    {
                        "id": "B001",
                        "tasks": [{"id": "T02"}]
                    }
                ]
            }
        ]
    });

    let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");

    let tasks = &merged["specifications"][0]["blueprints"][0]["tasks"];
    assert!(tasks.as_array().unwrap().iter().any(|t| t["id"] == "T01"));
    assert!(tasks.as_array().unwrap().iter().any(|t| t["id"] == "T02"));
}

#[test]
fn test_conflicting_status() {
    let base = json!({
        "tasks": [{"id": "T01", "status": "READY"}]
    });

    let local = json!({
        "tasks": [{"id": "T01", "status": "COMPLETED"}]
    });

    let remote = json!({
        "tasks": [{"id": "T01", "status": "STUCK"}]
    });

    let result = SemanticMergeEngine::resolve(&base, &local, &remote);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("Conflict"));
}

#[test]
fn test_identical_concurrent_changes() {
    let base = json!({"a": 1});
    let local = json!({"a": 2});
    let remote = json!({"a": 2});

    let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");
    assert_eq!(merged["a"], 2);
}

#[test]
fn test_prefix_conflict() {
    let base = json!({"a": {"b": 1}});
    let local = json!({"a": 2}); // Modifies parent
    let remote = json!({"a": {"b": 3}}); // Modifies child

    let result = SemanticMergeEngine::resolve(&base, &local, &remote);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("<->"));
}

#[test]
fn test_is_prefix_edge_cases() {
    assert!(!is_prefix("/a", "/a"));
    assert!(is_prefix("/a", "/a/b"));
    assert!(!is_prefix("/a", "/ab"));
    assert!(!is_prefix("/a/b", "/a/c"));
    assert!(is_prefix("/a", "/a/"));
    assert!(!is_prefix("/a/b", "/a"));
}

#[test]
fn test_is_array_index_path_edge_cases() {
    let root = json!({"tasks": [{"id": "T1"}], "nested": {"arr": [1]}});
    assert!(is_array_index_path("/tasks/0", &root));
    assert!(is_array_index_path("/nested/arr/0", &root));
    assert!(!is_array_index_path("/tasks/id", &root));
    assert!(!is_array_index_path("/missing/0", &root));
    assert!(!is_array_index_path("", &root));
    assert!(!is_array_index_path("/tasks/0/extra", &root));
    assert!(!is_array_index_path("/tasks/1/extra", &root)); // Out of bounds head
    assert!(!is_array_index_path("/nested/0", &root)); // Not an array
}

#[test]
fn test_get_op_path_variants() {
    let path = "/a".to_string();

    let ops = vec![
        PatchOperation::Add(serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap()),
        PatchOperation::Remove(serde_json::from_value(json!({ "path": path })).unwrap()),
        PatchOperation::Replace(
            serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap(),
        ),
        PatchOperation::Move(
            serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
        ),
        PatchOperation::Copy(
            serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
        ),
        PatchOperation::Test(serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap()),
    ];

    for op in ops {
        assert_eq!(get_op_path(&op), "/a");
    }
}

#[test]
fn test_get_op_value_variants() {
    let val = json!(1);
    let path = "/a".to_string();

    let add_op =
        PatchOperation::Add(serde_json::from_value(json!({ "path": path, "value": val })).unwrap());
    let replace_op = PatchOperation::Replace(
        serde_json::from_value(json!({ "path": path, "value": val })).unwrap(),
    );
    let test_op = PatchOperation::Test(
        serde_json::from_value(json!({ "path": path, "value": val })).unwrap(),
    );
    let remove_op =
        PatchOperation::Remove(serde_json::from_value(json!({ "path": path })).unwrap());
    let move_op = PatchOperation::Move(
        serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
    );
    let copy_op = PatchOperation::Copy(
        serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
    );

    assert_eq!(get_op_value(&add_op), &val);
    assert_eq!(get_op_value(&replace_op), &val);
    assert_eq!(get_op_value(&test_op), &val);
    assert_eq!(get_op_value(&remove_op), &Value::Null);
    assert_eq!(get_op_value(&move_op), &Value::Null);
    assert_eq!(get_op_value(&copy_op), &Value::Null);
}

#[test]
fn test_merge_error_display() {
    let err = MergeError::MergeConflict {
        path: "/a".to_string(),
        local: Box::new(json!(1)),
        remote: Box::new(json!(2)),
    };
    let s = format!("{}", err);
    assert!(s.contains("Conflict at /a"));
    assert!(s.contains("local=1"));
    assert!(s.contains("remote=2"));

    let err2 = MergeError::PatchError("failed".to_string());
    assert_eq!(format!("{}", err2), "Patch error: failed");
}

#[test]
fn test_merge_error_debug_and_eq() {
    let err = MergeError::PatchError("fail".to_string());
    let err2 = MergeError::PatchError("fail".to_string());
    assert_eq!(err, err2);
    let _ = format!("{:?}", err);

    let conflict = MergeError::MergeConflict {
        path: "/a".to_string(),
        local: Box::new(json!(1)),
        remote: Box::new(json!(2)),
    };
    let conflict2 = MergeError::MergeConflict {
        path: "/a".to_string(),
        local: Box::new(json!(1)),
        remote: Box::new(json!(2)),
    };
    assert_eq!(conflict, conflict2);
    let _ = format!("{:?}", conflict);
    assert_ne!(err, conflict);
}

#[test]
fn test_merge_patch_error_out_of_bounds_array() {
    let base = json!([1, 2, 3]);
    let local = json!([1, 2, 3, 4]);
    let remote = json!([1]);
    let result = SemanticMergeEngine::resolve(&base, &local, &remote);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("Patch error"));
}

#[test]
fn test_schema_integrity_and_complex_merge() {
    use jsonschema::Validator;
    let schema = json!({
        "type": "object",
        "properties": {
            "tasks": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "status": { "enum": ["READY", "COMPLETED", "STUCK"] }
                    },
                    "required": ["id", "status"]
                }
            }
        }
    });
    let validator = Validator::new(&schema).unwrap();
    let base = json!({"tasks": [{"id": "T1", "status": "READY"}]});
    let local =
        json!({"tasks": [{"id": "T1", "status": "READY"}, {"id": "T2", "status": "READY"}]});
    let remote = json!({"tasks": [{"id": "T1", "status": "COMPLETED"}]});
    let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");
    assert!(validator.is_valid(&merged));
}

#[test]
fn test_is_array_index_path_comprehensive() {
    let root = json!({"a": [{"b": [10, 20]}], "c": 1});
    assert!(is_array_index_path("/a/0", &root));
    assert!(is_array_index_path("/a/0/b/1", &root));
    assert!(is_array_index_path("/a/1", &root));
    assert!(is_array_index_path("/a/0/b/2", &root));
    assert!(is_array_index_path("/a/-", &root));
    assert!(!is_array_index_path("/a/0/b/3", &root));
    assert!(!is_array_index_path("/c/0", &root));
    assert!(!is_array_index_path("/d/0", &root));
    assert!(!is_array_index_path("/a/x/0", &root));
    assert!(!is_array_index_path("/a", &root));
    assert!(!is_array_index_path("/", &root));
}

#[test]
fn test_merge_conflict_prefix_reverse() {
    let base = json!({"a": {"b": 1}});
    let local = json!({"a": {"b": 2}});
    let remote = json!({"a": 3});
    let result = SemanticMergeEngine::resolve(&base, &local, &remote);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("<->"));
}

#[test]
fn test_merge_error_partial_eq() {
    let e1 = MergeError::PatchError("a".into());
    let e2 = MergeError::PatchError("b".into());
    assert_ne!(e1, e2);
    let c1 = MergeError::MergeConflict {
        path: "p".into(),
        local: Box::new(json!(1)),
        remote: Box::new(json!(2)),
    };
    let c2 = MergeError::MergeConflict {
        path: "p".into(),
        local: Box::new(json!(1)),
        remote: Box::new(json!(3)),
    };
    assert_ne!(c1, c2);
}

#[test]
fn test_is_prefix_root() {
    assert!(is_prefix("/", "/a"));
    assert!(is_prefix("/", "/a/b"));
    assert!(!is_prefix("/a", "/"));
    assert!(!is_prefix("/", "/"));
}

#[test]
fn test_is_prefix_comprehensive() {
    assert!(is_prefix("/a", "/a/b"));
    assert!(!is_prefix("/a", "/ab"));
    assert!(!is_prefix("/a", "/a"));
    assert!(is_prefix("/a/b", "/a/b/c"));
    assert!(!is_prefix("/a/b", "/a/c"));
}

#[test]
fn test_is_array_index_path_resolution_failures() {
    let root = json!({ "a": [1, 2], "b": { "c": 3 } });
    // Valid array index path (at the end is OK for add)
    assert!(is_array_index_path("/a/2", &root));

    // Too far out of bounds index is not considered an array index path for patch safety
    assert!(!is_array_index_path("/a/5", &root));

    // Intermediate path doesn't exist
    assert!(!is_array_index_path("/missing/0", &root));

    // Intermediate path is not an object (so part cannot be resolved)
    assert!(!is_array_index_path("/a/0/extra", &root));

    // Intermediate path is not an array but part is numeric
    assert!(!is_array_index_path("/b/c/0", &root));
}

#[test]
fn test_resolve_concurrent_array_additions() {
    let base = json!({ "tasks": [ { "id": "T1" } ] });
    let local = json!({ "tasks": [ { "id": "T2" }, { "id": "T1" } ] });
    let remote = json!({ "tasks": [ { "id": "T1" }, { "id": "T3" } ] });

    // Both add to the same array. In JSON patch, 'add' at index 0 shifts, so they should both work.
    let merged =
        SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge concurrent adds");
    let tasks = merged["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
}

#[test]
fn test_get_op_value_edge_cases() {
    // Already covered mostly, but ensures the '_' catch-all in get_op_value is hit for Move/Copy
    let path = "/a".to_string();
    let move_op = PatchOperation::Move(
        serde_json::from_value(json!({ "from": "/b", "path": path })).unwrap(),
    );
    assert_eq!(get_op_value(&move_op), &Value::Null);
}

#[test]
fn test_merge_object_simple_append() {
    let base = json!({
        "tasks": {
            "T1": { "status": "COMPLETED" }
        }
    });
    let local = json!({
        "tasks": {
            "T1": { "status": "COMPLETED" },
            "T2": { "status": "READY" }
        }
    });
    let remote = json!({
        "tasks": {
            "T1": { "status": "COMPLETED" },
            "T3": { "status": "READY" }
        }
    });

    let merged = SemanticMergeEngine::resolve(&base, &local, &remote).unwrap();

    assert_eq!(merged["tasks"]["T1"]["status"], "COMPLETED");
    assert_eq!(merged["tasks"]["T2"]["status"], "READY");
    assert_eq!(merged["tasks"]["T3"]["status"], "READY");
}

#[test]
fn test_merge_prefix_overlap_conflict() {
    let base = json!({
        "task": { "id": "T1", "meta": { "owner": "alice" } }
    });
    let local = json!({
        "task": { "id": "T1", "meta": { "owner": "bob" } }
    });
    let remote = json!({
        "task": { "id": "T1", "meta": "DELETED" }
    });

    // Local changes meta.owner, Remote changes meta itself.
    let result = SemanticMergeEngine::resolve(&base, &local, &remote);
    assert!(result.is_err(), "Should detect prefix overlap conflict");
}
