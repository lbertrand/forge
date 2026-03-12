use fs2::FileExt;
use std::env;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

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

static TEST_MUTEX: Mutex<()> = Mutex::new(());

impl SerialLock {
    pub fn lock(&self) -> anyhow::Result<SerialLockGuard<'static>> {
        // First acquire the in-process mutex, handling poisoning gracefully
        let guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());

        // Then acquire the cross-process file lock
        let lock_path = env::temp_dir().join("forge-serial-test.lock");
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
        // We skip existence check during tests because binaries might not be built yet
        // and we want to maintain hermeticity (RE-4).
        assert!(bin.to_string_lossy().contains("forge-cli"));
    }

    #[test]
    fn test_get_the_furnace_bin() {
        let bin = get_the_furnace_bin().expect("Should return a path");
        assert!(bin.to_string_lossy().contains("the-furnace"));
    }

    #[test]
    fn test_get_bin_paths_no_deps() {
        // 1. Path with deps (normal test run)
        let path = PathBuf::from("/target/debug/deps/test");
        let bin = get_forge_cli_bin_from(path.clone()).unwrap();
        assert!(bin.to_string_lossy().contains("forge-cli"));
        assert!(bin.to_string_lossy().contains("target/debug"));

        let bin_f = get_the_furnace_bin_from(path).unwrap();
        assert!(bin_f.to_string_lossy().contains("the-furnace"));

        // 2. Path without deps (normal binary run)
        let path = PathBuf::from("/target/debug/test");
        let bin = get_forge_cli_bin_from(path.clone()).unwrap();
        assert!(bin.to_string_lossy().contains("forge-cli"));
        assert!(bin.to_string_lossy().contains("/target/debug/forge-cli"));

        let bin_f = get_the_furnace_bin_from(path).unwrap();
        assert!(bin_f.to_string_lossy().contains("the-furnace"));

        // 3. No parent (root)
        let path = PathBuf::from("/");
        assert!(get_forge_cli_bin_from(path.clone()).is_none());
        assert!(get_the_furnace_bin_from(path).is_none());
    }

    #[test]
    fn test_serial_lock() {
        let lock = SERIAL_TEST.lock().expect("Should acquire serial lock");
        // Drop lock explicitly or let it go out of scope
        drop(lock);
    }
}
