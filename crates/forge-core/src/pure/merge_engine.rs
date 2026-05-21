use json_patch::{PatchOperation, diff, patch};
use serde_json::Value;
use anyhow::{Result, anyhow};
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
        patch(&mut result, &patch_l)
            .map_err(|e| anyhow!(MergeError::PatchError(e.to_string())))?;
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
    }
}
