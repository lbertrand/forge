use crate::transaction::get_thread_lock;
use crate::validator::SchemaValidator;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use serde::de::DeserializeOwned;
use std::path::Path;

pub fn read_registry<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let json_path = path.with_extension("json");

    let actual_path = if json_path.exists() {
        json_path
    } else {
        path.to_path_buf()
    };

    let lock = get_thread_lock(&path.with_extension("json"));
    let _guard = lock.lock().unwrap();

    let file = std::fs::File::open(&actual_path)?;
    file.lock_shared()?;

    let content = std::fs::read_to_string(&actual_path)?;
    let trimmed_content = content.trim();

    if trimmed_content.is_empty() {
        return Err(anyhow::anyhow!("File is empty: {:?}", actual_path));
    }

    let value = serde_json::from_str(trimmed_content)?;

    let _ = file.unlock();
    Ok(value)
}

pub fn get_validator_for_path(path: &Path) -> Option<SchemaValidator> {
    let forge_root = WorkspaceManager::find_forge_root_from(path)?;
    Some(SchemaValidator::for_root(forge_root))
}
