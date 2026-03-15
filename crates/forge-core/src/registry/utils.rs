use anyhow::Result;
use serde::de::DeserializeOwned;
use std::path::Path;
use crate::transaction::get_thread_lock;

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let lock = get_thread_lock(path);
    let _guard = lock.lock().unwrap();

    let file = std::fs::File::open(path)?;
    file.lock_shared()?;

    let content = std::fs::read_to_string(path)?;
    let value = serde_json::from_str(&content)?;

    let _ = file.unlock();
    Ok(value)
}
