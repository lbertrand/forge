use fs2::FileExt;
use std::env;
use std::fs::File;
use std::path::PathBuf;
use tokio::sync::{Mutex, MutexGuard};

/// Resolves the forge-cli executable path relative to the current executable.
pub fn get_forge_cli_bin() -> Option<PathBuf> {
    get_forge_cli_bin_from(env::current_exe().ok()?)
}

fn get_forge_cli_bin_from(mut exe: PathBuf) -> Option<PathBuf> {
    // If we are in target/debug/deps/test-exe, we want target/debug/forge-cli
    if let Some(parent) = exe.parent() {
        if parent.ends_with("deps") {
            exe.pop(); // Pop test name
            exe.pop(); // Pop deps folder
        } else {
            exe.pop(); // Pop current exe name
        }
    } else {
        return None;
    }
    exe.push("forge-cli");

    Some(exe)
}

/// Resolves the the-furnace executable path relative to the current executable.
pub fn get_the_furnace_bin() -> Option<PathBuf> {
    get_the_furnace_bin_from(env::current_exe().ok()?)
}

fn get_the_furnace_bin_from(mut exe: PathBuf) -> Option<PathBuf> {
    // If we are in target/debug/deps/test-exe, we want target/debug/the-furnace
    if let Some(parent) = exe.parent() {
        if parent.ends_with("deps") {
            exe.pop(); // Pop test name
            exe.pop(); // Pop deps folder
        } else {
            exe.pop(); // Pop current exe name
        }
    } else {
        return None;
    }
    exe.push("the-furnace");

    Some(exe)
}

/// A global lock for tests that must run serially.
pub struct SerialLock;

pub struct SerialLockGuard<'a> {
    _mutex_guard: MutexGuard<'a, ()>,
    _file_lock: File,
}

static TEST_MUTEX: std::sync::LazyLock<Mutex<()>> = std::sync::LazyLock::new(|| Mutex::new(()));

impl SerialLock {
    pub async fn lock(&self) -> anyhow::Result<SerialLockGuard<'static>> {
        // First acquire the in-process mutex
        let guard = TEST_MUTEX.lock().await;

        // Then acquire the cross-process file lock
        let lock_path =
            env::temp_dir().join(format!("forge-serial-test-{}.lock", std::process::id()));
        let file = File::create(lock_path)?;
        file.lock_exclusive()?;

        Ok(SerialLockGuard {
            _mutex_guard: guard,
            _file_lock: file,
        })
    }
}

pub static SERIAL_TEST: SerialLock = SerialLock;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_forge_cli_bin() {
        let bin = get_forge_cli_bin().expect("Should return a path");
        assert!(bin.to_string_lossy().contains("forge-cli"));
    }

    #[test]
    fn test_get_the_furnace_bin() {
        let bin = get_the_furnace_bin().expect("Should return a path");
        assert!(bin.to_string_lossy().contains("the-furnace"));
    }

    #[tokio::test]
    async fn test_serial_lock() {
        let lock = SERIAL_TEST
            .lock()
            .await
            .expect("Should acquire serial lock");
        drop(lock);
    }
}
