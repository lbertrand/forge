use crate::registry::migration::get_migration_engine;
use crate::transaction::get_thread_lock;
use crate::validator::SchemaValidator;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use serde::de::DeserializeOwned;
use std::path::Path;

pub fn read_registry<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let (result, _, _) = read_registry_with_version(path)?;
    Ok(result)
}

pub fn read_registry_with_version<T: DeserializeOwned>(path: &Path) -> Result<(T, u32, u32)> {
    let json_path = path.with_extension("json");

    let actual_path = if json_path.exists() {
        json_path
    } else {
        path.to_path_buf()
    };

    if !actual_path.exists() {
        return Err(anyhow::anyhow!(
            "Registry file not found at: {:?}",
            actual_path
        ));
    }

    let lock = get_thread_lock(&path.with_extension("json"));
    let _guard = lock.lock().unwrap();

    let mut file = std::fs::File::open(&actual_path)
        .map_err(|e| anyhow::anyhow!("Failed to open registry file at {:?}: {}", actual_path, e))?;
    file.lock_shared()?;

    use std::io::Read;
    let mut content = String::new();
    file.read_to_string(&mut content)
        .map_err(|e| anyhow::anyhow!("Failed to read registry file at {:?}: {}", actual_path, e))?;
    let trimmed_content = content.trim();

    if trimmed_content.is_empty() {
        return Err(anyhow::anyhow!("Registry file is empty: {:?}", actual_path));
    }

    let value: serde_json::Value = serde_json::from_str(trimmed_content).map_err(|e| {
        anyhow::anyhow!(
            "Failed to parse registry file at {:?} as JSON: {}",
            actual_path,
            e
        )
    })?;

    // Apply migrations
    let engine = get_migration_engine();
    let initial_version = engine.get_version(&value);
    let migrated_value = engine.migrate(value).map_err(|e| {
        anyhow::anyhow!(
            "Failed to migrate registry file at {:?}: {}",
            actual_path,
            e
        )
    })?;
    let final_version = engine.get_version(&migrated_value);

    let result = serde_json::from_value(migrated_value).map_err(|e| {
        anyhow::anyhow!(
            "Failed to deserialize registry file at {:?} after migration: {}",
            actual_path,
            e
        )
    })?;

    let _ = file.unlock();
    Ok((result, initial_version, final_version))
}

pub fn get_validator_for_path(path: &Path) -> Option<SchemaValidator> {
    let forge_root = WorkspaceManager::find_forge_root_from(path)?;
    Some(SchemaValidator::for_root(forge_root))
}
