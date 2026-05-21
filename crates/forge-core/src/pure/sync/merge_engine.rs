use json_patch::{PatchOperation, diff};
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
    pub fn merge(base: &Value, local: &Value, remote: &Value) -> Result<Value, MergeError> {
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

                    return Err(MergeError::MergeConflict {
                        path: path_l.to_string(),
                        local: Box::new(get_op_value(op_l).clone()),
                        remote: Box::new(get_op_value(op_r).clone()),
                    });
                }

                // Prefix conflict: one modifies/removes a parent, another modifies a child.
                if is_prefix(path_l, path_r) || is_prefix(path_r, path_l) {
                    return Err(MergeError::MergeConflict {
                        path: format!("{} <-> {}", path_l, path_r),
                        local: Box::new(get_op_value(op_l).clone()),
                        remote: Box::new(get_op_value(op_r).clone()),
                    });
                }
            }
        }

        let mut result = remote.clone();
        json_patch::patch(&mut result, &patch_l)
            .map_err(|e| MergeError::PatchError(e.to_string()))?;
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
        _ => &Value::Null,
    }
}

fn is_prefix(prefix: &str, path: &str) -> bool {
    if prefix == path {
        return false;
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

    current.is_array() && last.parse::<usize>().is_ok()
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

        let merged = SemanticMergeEngine::merge(&base, &local, &remote).expect("Should merge");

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

        let result = SemanticMergeEngine::merge(&base, &local, &remote);
        assert!(matches!(result, Err(MergeError::MergeConflict { .. })));
    }

    #[test]
    fn test_schema_integrity_and_complex_merge() {
        let base = json!({
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Spec 1",
                    "blueprints": [
                        {
                            "id": "B001",
                            "tasks": [
                                {"id": "T01", "status": "READY"}
                            ]
                        }
                    ]
                }
            ]
        });

        // Local adds a new specification
        let local = json!({
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Spec 1",
                    "blueprints": [
                        {
                            "id": "B001",
                            "tasks": [
                                {"id": "T01", "status": "READY"}
                            ]
                        }
                    ]
                },
                {
                    "id": "S0002",
                    "title": "Spec 2",
                    "blueprints": []
                }
            ]
        });

        // Remote updates status of T01
        let remote = json!({
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Spec 1",
                    "blueprints": [
                        {
                            "id": "B001",
                            "tasks": [
                                {"id": "T01", "status": "IN_PROGRESS"}
                            ]
                        }
                    ]
                }
            ]
        });

        let merged = SemanticMergeEngine::merge(&base, &local, &remote).expect("Should merge");

        // Verify both changes are present
        assert_eq!(merged["specifications"].as_array().unwrap().len(), 2);
        assert_eq!(
            merged["specifications"][0]["blueprints"][0]["tasks"][0]["status"],
            "IN_PROGRESS"
        );
        assert_eq!(merged["specifications"][1]["id"], "S0002");
    }

    #[test]
    fn test_merge_error_display() {
        let conflict = MergeError::MergeConflict {
            path: "/a/b".to_string(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        assert_eq!(
            format!("{}", conflict),
            "Conflict at /a/b: local=1, remote=2"
        );

        let patch_err = MergeError::PatchError("test error".to_string());
        assert_eq!(format!("{}", patch_err), "Patch error: test error");
    }

    #[test]
    fn test_prefix_conflict() {
        let base = json!({"a": {"b": 1}});
        let local = json!({"a": 2}); // Modifies parent
        let remote = json!({"a": {"b": 3}}); // Modifies child

        let result = SemanticMergeEngine::merge(&base, &local, &remote);
        assert!(matches!(
            result,
            Err(MergeError::MergeConflict { ref path, .. }) if path.contains("<->")
        ));
    }

    #[test]
    fn test_is_prefix_edge_cases() {
        assert!(!is_prefix("/a", "/a"));
        assert!(is_prefix("/a", "/a/b"));
        assert!(!is_prefix("/a", "/ab"));
        assert!(!is_prefix("/a/b", "/a/c"));
        assert!(is_prefix("/a", "/a/"));
    }

    #[test]
    fn test_is_array_index_path_edge_cases() {
        let root = json!({"tasks": [{"id": "T1"}]});
        assert!(is_array_index_path("/tasks/0", &root));
        assert!(!is_array_index_path("/tasks/id", &root));
        assert!(!is_array_index_path("/missing/0", &root));
        assert!(!is_array_index_path("", &root));
        assert!(!is_array_index_path("/tasks/0/extra", &root));
        assert!(!is_array_index_path("/b/0", &root));

        let root2 = json!([[1]]);
        assert!(!is_array_index_path("/1/0", &root2));
    }

    #[test]
    fn test_get_op_path_variants() {
        use json_patch::{
            AddOperation, CopyOperation, MoveOperation, RemoveOperation, ReplaceOperation,
            TestOperation,
        };

        assert_eq!(
            get_op_path(&PatchOperation::Add(AddOperation {
                path: "/a".parse().unwrap(),
                value: json!(1)
            })),
            "/a"
        );
        assert_eq!(
            get_op_path(&PatchOperation::Remove(RemoveOperation {
                path: "/a".parse().unwrap()
            })),
            "/a"
        );
        assert_eq!(
            get_op_path(&PatchOperation::Replace(ReplaceOperation {
                path: "/a".parse().unwrap(),
                value: json!(1)
            })),
            "/a"
        );
        assert_eq!(
            get_op_path(&PatchOperation::Move(MoveOperation {
                from: "/b".parse().unwrap(),
                path: "/a".parse().unwrap()
            })),
            "/a"
        );
        assert_eq!(
            get_op_path(&PatchOperation::Copy(CopyOperation {
                from: "/b".parse().unwrap(),
                path: "/a".parse().unwrap()
            })),
            "/a"
        );
        assert_eq!(
            get_op_path(&PatchOperation::Test(TestOperation {
                path: "/a".parse().unwrap(),
                value: json!(1)
            })),
            "/a"
        );
    }

    #[test]
    fn test_get_op_value_variants() {
        use json_patch::{AddOperation, RemoveOperation, ReplaceOperation};

        assert_eq!(
            get_op_value(&PatchOperation::Add(AddOperation {
                path: "/a".parse().unwrap(),
                value: json!(1)
            })),
            &json!(1)
        );
        assert_eq!(
            get_op_value(&PatchOperation::Replace(ReplaceOperation {
                path: "/a".parse().unwrap(),
                value: json!(2)
            })),
            &json!(2)
        );
        assert_eq!(
            get_op_value(&PatchOperation::Remove(RemoveOperation {
                path: "/a".parse().unwrap()
            })),
            &Value::Null
        );
    }

    #[test]
    fn test_identical_concurrent_changes() {
        let base = json!({"a": 1});
        let local = json!({"a": 2});
        let remote = json!({"a": 2});

        let merged = SemanticMergeEngine::merge(&base, &local, &remote).expect("Should merge");
        assert_eq!(merged["a"], 2);
    }

    #[test]
    fn test_is_array_index_path_missing_index() {
        let root = json!({"tasks": [{"id": "T1"}]});
        // Path /tasks/1/id - 1 is a valid usize but index doesn't exist in tasks
        assert!(!is_array_index_path("/tasks/1/id", &root));
    }

    #[test]
    fn test_merge_error_debug_and_eq() {
        let err1 = MergeError::MergeConflict {
            path: "/a".to_string(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        let err2 = MergeError::MergeConflict {
            path: "/a".to_string(),
            local: Box::new(json!(1)),
            remote: Box::new(json!(2)),
        };
        assert_eq!(err1, err2);
        let _ = format!("{:?}", err1);
    }

    #[test]
    fn test_get_op_value_uncovered_variants() {
        use json_patch::{CopyOperation, MoveOperation, TestOperation};

        assert_eq!(
            get_op_value(&PatchOperation::Move(MoveOperation {
                from: "/b".parse().unwrap(),
                path: "/a".parse().unwrap()
            })),
            &Value::Null
        );
        assert_eq!(
            get_op_value(&PatchOperation::Copy(CopyOperation {
                from: "/b".parse().unwrap(),
                path: "/a".parse().unwrap()
            })),
            &Value::Null
        );
        assert_eq!(
            get_op_value(&PatchOperation::Test(TestOperation {
                path: "/a".parse().unwrap(),
                value: json!(1)
            })),
            &Value::Null
        );
    }

    #[test]
    fn test_is_array_index_path_root() {
        let root = json!([1, 2]);
        assert!(is_array_index_path("/0", &root));
    }

    #[test]
    fn test_merge_patch_error_concurrent_remove() {
        let base = json!({"a": 1});
        let local = json!({});
        let remote = json!({});

        let result = SemanticMergeEngine::merge(&base, &local, &remote);
        assert!(matches!(result, Err(MergeError::PatchError(_))));
    }

    #[test]
    fn test_prefix_conflict_reversed() {
        let base = json!({"a": {"b": 1}});
        let local = json!({"a": {"b": 2}}); // path_l = /a/b
        let remote = json!({"a": 3}); // path_r = /a
        let result = SemanticMergeEngine::merge(&base, &local, &remote);
        assert!(
            matches!(result, Err(MergeError::MergeConflict { ref path, .. }) if path.contains("<->"))
        );
    }
}
