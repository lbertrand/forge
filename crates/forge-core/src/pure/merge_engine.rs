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

pub(crate) fn get_op_path(op: &PatchOperation) -> &str {
    match op {
        PatchOperation::Add(o) => o.path.as_str(),
        PatchOperation::Remove(o) => o.path.as_str(),
        PatchOperation::Replace(o) => o.path.as_str(),
        PatchOperation::Move(o) => o.path.as_str(),
        PatchOperation::Copy(o) => o.path.as_str(),
        PatchOperation::Test(o) => o.path.as_str(),
    }
}

pub(crate) fn get_op_value(op: &PatchOperation) -> &Value {
    match op {
        PatchOperation::Add(o) => &o.value,
        PatchOperation::Replace(o) => &o.value,
        PatchOperation::Test(o) => &o.value,
        _ => &Value::Null,
    }
}

pub(crate) fn is_prefix(prefix: &str, path: &str) -> bool {
    if prefix == path {
        return false;
    }
    if prefix == "/" {
        return path.starts_with("/");
    }
    path.starts_with(prefix) && path.as_bytes().get(prefix.len()) == Some(&b'/')
}

pub(crate) fn is_array_index_path(path: &str, root: &Value) -> bool {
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

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn prove_is_prefix_no_panic() {
        let mut buf_prefix: [u8; 5] = kani::any();
        let mut buf_path: [u8; 5] = kani::any();

        // Constrain bytes to ASCII to ensure they are valid UTF-8
        for i in 0..5 {
            kani::assume(buf_prefix[i] <= 127);
            kani::assume(buf_path[i] <= 127);
        }

        let prefix = unsafe { std::str::from_utf8_unchecked(&buf_prefix) };
        let path = unsafe { std::str::from_utf8_unchecked(&buf_path) };

        let _ = is_prefix(prefix, path);
    }
}
