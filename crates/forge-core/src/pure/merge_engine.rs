use anyhow::{Result, anyhow};
use json_patch::{PatchOperation, diff, patch};
use serde_json::Value;
use std::fmt;

#[derive(Debug, PartialEq)]
pub enum MergeError {
    MergeConflict {
        path: String,
        local: Box<Value>,
        remote: Box<Value>,
    },
    PatchError(String),
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MergeError::MergeConflict {
                path,
                local,
                remote,
            } => {
                write!(
                    f,
                    "Conflict at {}: local={}, remote={}",
                    path, local, remote
                )
            }
            MergeError::PatchError(e) => write!(f, "Patch error: {}", e),
        }
    }
}

pub struct SemanticMergeEngine;

impl SemanticMergeEngine {
    /// Merges local changes into remote state using base as the common ancestor.
    /// Returns Result<Value> following blueprint B001 contract.
    pub fn resolve(base: &Value, local: &Value, remote: &Value) -> Result<Value> {
        let patch_l = diff(base, local);
        let patch_r = diff(base, remote);

        for op_l in &patch_l.0 {
            let path_l = get_op_path(op_l);
            for op_r in &patch_r.0 {
                let path_r = get_op_path(op_r);

                if path_l == path_r {
                    if op_l == op_r {
                        continue;
                    }

                    // Special case: Allow concurrent 'add' to arrays at the same index.
                    // json-patch 'add' to an array index shifts elements, so it's not a lossy conflict.
                    if is_array_index_path(path_l, base)
                        && matches!(op_l, PatchOperation::Add(_))
                        && matches!(op_r, PatchOperation::Add(_))
                    {
                        continue;
                    }

                    return Err(anyhow!(MergeError::MergeConflict {
                        path: path_l.to_string(),
                        local: Box::new(get_op_value(op_l).clone()),
                        remote: Box::new(get_op_value(op_r).clone()),
                    }));
                }

                // Prefix conflict: one modifies/removes a parent, another modifies a child.
                if is_prefix(path_l, path_r) || is_prefix(path_r, path_l) {
                    return Err(anyhow!(MergeError::MergeConflict {
                        path: format!("{} <-> {}", path_l, path_r),
                        local: Box::new(get_op_value(op_l).clone()),
                        remote: Box::new(get_op_value(op_r).clone()),
                    }));
                }
            }
        }

        let mut result = remote.clone();
        patch(&mut result, &patch_l).map_err(|e| anyhow!(MergeError::PatchError(e.to_string())))?;
        Ok(result)
    }
}

fn get_op_path(op: &PatchOperation) -> &str {
    match op {
        PatchOperation::Add(o) => o.path.as_str(),
        PatchOperation::Remove(o) => o.path.as_str(),
        PatchOperation::Replace(o) => o.path.as_str(),
        PatchOperation::Move(o) => o.path.as_str(),
        PatchOperation::Copy(o) => o.path.as_str(),
        PatchOperation::Test(o) => o.path.as_str(),
    }
}

fn get_op_value(op: &PatchOperation) -> &Value {
    match op {
        PatchOperation::Add(o) => &o.value,
        PatchOperation::Replace(o) => &o.value,
        PatchOperation::Test(o) => &o.value,
        _ => &Value::Null,
    }
}

fn is_prefix(prefix: &str, path: &str) -> bool {
    if prefix == path {
        return false;
    }
    if prefix == "/" {
        return path.starts_with("/");
    }
    path.starts_with(prefix) && path.as_bytes().get(prefix.len()) == Some(&b'/')
}

fn is_array_index_path(path: &str, root: &Value) -> bool {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let (last, head) = match parts.split_last() {
        Some(res) => res,
        None => return false,
    };
    let mut current = root;
    for part in head {
        if let Some(next) = current.get(*part) {
            current = next;
        } else if let Ok(idx) = part.parse::<usize>() {
            if let Some(next) = current.get(idx) {
                current = next;
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
    if let Some(arr) = current.as_array() {
        if *last == "-" {
            return true;
        }
        if let Ok(idx) = last.parse::<usize>() {
            return idx <= arr.len();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
            PatchOperation::Add(
                serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap(),
            ),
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
            PatchOperation::Test(
                serde_json::from_value(json!({ "path": path, "value": 1 })).unwrap(),
            ),
        ];

        for op in ops {
            assert_eq!(get_op_path(&op), "/a");
        }
    }

    #[test]
    fn test_get_op_value_variants() {
        let val = json!(1);
        let path = "/a".to_string();

        let add_op = PatchOperation::Add(
            serde_json::from_value(json!({ "path": path, "value": val })).unwrap(),
        );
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
        // Base has 3 elements
        let base = json!([1, 2, 3]);
        // Local adds a 4th at index 3
        let local = json!([1, 2, 3, 4]);
        // Remote removes the 2nd and 3rd, shrinking to 1 element
        let remote = json!([1]);

        // Conflict detection:
        // Local op: Add /3 4
        // Remote ops: Remove /1, Remove /1 (from base [1, 2, 3])
        // No path equality or prefix match between /3 and /1.
        // But patch will fail to add to index 3 of a 1-element array.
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

        let base = json!({
            "tasks": [{"id": "T1", "status": "READY"}]
        });
        let local = json!({
            "tasks": [
                {"id": "T1", "status": "READY"},
                {"id": "T2", "status": "READY"}
            ]
        });
        let remote = json!({
            "tasks": [
                {"id": "T1", "status": "COMPLETED"}
            ]
        });

        let merged = SemanticMergeEngine::resolve(&base, &local, &remote).expect("Should merge");
        assert!(
            validator.is_valid(&merged),
            "Merged JSON must adhere to schema"
        );

        let tasks = merged["tasks"].as_array().unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0]["status"], "COMPLETED");
        assert_eq!(tasks[1]["id"], "T2");
    }

    #[test]
    fn test_is_array_index_path_comprehensive() {
        let root = json!({
            "a": [
                {"b": [10, 20]}
            ],
            "c": 1
        });
        // Success cases
        assert!(is_array_index_path("/a/0", &root));
        assert!(is_array_index_path("/a/0/b/1", &root));
        assert!(is_array_index_path("/a/1", &root)); // End of array
        assert!(is_array_index_path("/a/0/b/2", &root)); // End of array
        assert!(is_array_index_path("/a/-", &root)); // RFC 6902 '-'

        // Failure cases
        assert!(!is_array_index_path("/a/0/b/3", &root)); // Truly out of bounds in head/last
        assert!(!is_array_index_path("/c/0", &root)); // Not an array in head
        assert!(!is_array_index_path("/d/0", &root)); // Missing key in head
        assert!(!is_array_index_path("/a/x/0", &root)); // Invalid index in head
        assert!(!is_array_index_path("/a", &root)); // Not pointing to an element
        assert!(!is_array_index_path("/", &root)); // Root
    }

    #[test]
    fn test_merge_conflict_prefix_reverse() {
        let base = json!({"a": {"b": 1}});
        let local = json!({"a": {"b": 2}}); // Modifies child
        let remote = json!({"a": 3}); // Modifies parent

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
}
