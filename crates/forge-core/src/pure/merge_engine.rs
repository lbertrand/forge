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
        let local_patch = diff(base, local);
        let remote_patch = diff(base, remote);

        for local_operation in &local_patch.0 {
            let local_path = get_op_path(local_operation);
            for remote_operation in &remote_patch.0 {
                let remote_path = get_op_path(remote_operation);

                if local_path == remote_path {
                    if local_operation == remote_operation {
                        continue;
                    }

                    // Special case: Allow concurrent 'add' to arrays at the same index.
                    // json-patch 'add' to an array index shifts elements, so it's not a lossy conflict.
                    if is_array_index_path(local_path, base)
                        && matches!(local_operation, PatchOperation::Add(_))
                    {
                        continue;
                    }

                    return Err(anyhow!(MergeError::MergeConflict {
                        path: local_path.to_string(),
                        local: Box::new(get_op_value(local_operation).clone()),
                        remote: Box::new(get_op_value(remote_operation).clone()),
                    }));
                }

                // Prefix conflict: one modifies/removes a parent, another modifies a child.
                if is_prefix(local_path, remote_path) || is_prefix(remote_path, local_path) {
                    return Err(anyhow!(MergeError::MergeConflict {
                        path: format!("{} <-> {}", local_path, remote_path),
                        local: Box::new(get_op_value(local_operation).clone()),
                        remote: Box::new(get_op_value(remote_operation).clone()),
                    }));
                }
            }
        }

        let mut result = remote.clone();
        patch(&mut result, &local_patch)
            .map_err(|e| anyhow!(MergeError::PatchError(e.to_string())))?;
        Ok(result)
    }
}

pub(crate) fn get_op_path(operation: &PatchOperation) -> &str {
    match operation {
        PatchOperation::Add(op) => op.path.as_str(),
        PatchOperation::Remove(op) => op.path.as_str(),
        PatchOperation::Replace(op) => op.path.as_str(),
        PatchOperation::Move(op) => op.path.as_str(),
        PatchOperation::Copy(op) => op.path.as_str(),
        PatchOperation::Test(op) => op.path.as_str(),
    }
}

pub(crate) fn get_op_value(operation: &PatchOperation) -> &Value {
    match operation {
        PatchOperation::Add(op) => &op.value,
        PatchOperation::Replace(op) => &op.value,
        PatchOperation::Test(op) => &op.value,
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
    let path_segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let (last_segment, parent_segments) = match path_segments.split_last() {
        Some(res) => res,
        None => return false,
    };
    let mut current = root;
    for segment in parent_segments {
        if let Some(next) = current.get(*segment) {
            current = next;
        } else if let Ok(index) = segment.parse::<usize>() {
            if let Some(next) = current.get(index) {
                current = next;
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
    if let Some(array) = current.as_array() {
        if *last_segment == "-" {
            return true;
        }
        if let Ok(index) = last_segment.parse::<usize>() {
            return index <= array.len();
        }
    }
    false
}

#[cfg(kani)]
#[cfg_attr(mutants, mutants::skip)]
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
