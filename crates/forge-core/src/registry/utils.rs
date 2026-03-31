use crate::transaction::get_thread_lock;
use anyhow::Result;
use serde::de::DeserializeOwned;
use std::path::Path;

pub fn read_registry<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let toon_path = path.with_extension("toon");
    let json_path = path.with_extension("json");

    let (actual_path, is_toon) = if path.exists() {
        let is_toon = path.extension().and_then(|s| s.to_str()) == Some("toon");
        (path.to_path_buf(), is_toon)
    } else if toon_path.exists() {
        (toon_path, true)
    } else if json_path.exists() {
        (json_path, false)
    } else {
        // Fallback to original path to let it fail with standard IO error if needed
        let is_toon = path.extension().and_then(|s| s.to_str()) == Some("toon");
        (path.to_path_buf(), is_toon)
    };

    let lock = get_thread_lock(&path.with_extension("toon"));
    let _guard = lock.lock().unwrap();

    let file = std::fs::File::open(&actual_path)?;
    file.lock_shared()?;

    let content = std::fs::read_to_string(&actual_path)?;
    let trimmed_content = content.trim();
    
    let value = if is_toon {
        toon_format::decode_default(trimmed_content)?
    } else {
        serde_json::from_str(trimmed_content)?
    };

    let _ = file.unlock();
    Ok(value)
}
