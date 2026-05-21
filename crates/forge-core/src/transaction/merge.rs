use anyhow::{Result, anyhow};
use json_patch::{PatchOperation, diff, patch};
use serde_json::Value;

pub struct SemanticMergeEngine;

impl SemanticMergeEngine {
    pub fn resolve(base: &Value, local: &Value, remote: &Value) -> Result<Value> {
        let patch_l = diff(base, local);
        let patch_r = diff(base, remote);

        if patch_l.0.is_empty() {
            return Ok(remote.clone());
        }
        if patch_r.0.is_empty() {
            return Ok(local.clone());
        }

        // Conflict Detection
        for op_l in &patch_l.0 {
            for op_r in &patch_r.0 {
                if Self::is_conflicting(op_l, op_r) {
                    return Err(anyhow!(
                        "MergeConflict: overlapping operations on path {}",
                        Self::get_path(op_l)
                    ));
                }
            }
        }

        let mut merged = remote.clone();
        patch(&mut merged, &patch_l).map_err(|e| anyhow!("Patch application failed: {}", e))?;

        Ok(merged)
    }

    fn is_conflicting(l: &PatchOperation, r: &PatchOperation) -> bool {
        let path_l = Self::get_path(l);
        let path_r = Self::get_path(r);

        // If paths are identical
        if path_l == path_r {
            // If they are exactly the same operation, it's idempotent, not a conflict
            if l == r {
                return false;
            }

            // Concurrent Add operations on an array index (including /-) are NOT conflicts.
            // They represent two different insertions that can both be applied.
            if let (PatchOperation::Add(_), PatchOperation::Add(_)) = (l, r) {
                let parts: Vec<&str> = path_l.split('/').collect();
                if let Some(last) = parts.last()
                    && (*last == "-" || last.parse::<usize>().is_ok())
                {
                    return false;
                }
            }

            return true;
        }

        // If one path is a prefix of another, they overlap
        if path_l.starts_with(&format!("{}/", path_r))
            || path_r.starts_with(&format!("{}/", path_l))
        {
            return true;
        }

        false
    }

    fn get_path(op: &PatchOperation) -> &str {
        match op {
            PatchOperation::Add(o) => o.path.as_str(),
            PatchOperation::Remove(o) => o.path.as_str(),
            PatchOperation::Replace(o) => o.path.as_str(),
            PatchOperation::Move(o) => o.path.as_str(),
            PatchOperation::Copy(o) => o.path.as_str(),
            PatchOperation::Test(o) => o.path.as_str(),
        }
    }
}
