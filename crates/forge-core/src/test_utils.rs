use fs2::FileExt;
use std::env;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// Resolves the forge-cli executable path relative to the current executable.
pub fn get_forge_cli_bin() -> Option<PathBuf> {
    let mut exe = env::current_exe().ok()?;
    #[cfg(test)]
    println!("Current exe: {:?}", exe);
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
    exe.push(if cfg!(windows) {
        "forge-cli.exe"
    } else {
        "forge-cli"
    });
    Some(exe)
}

/// Resolves the the-furnace executable path relative to the current executable.
pub fn get_the_furnace_bin() -> Option<PathBuf> {
    let mut exe = env::current_exe().ok()?;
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
    exe.push(if cfg!(windows) {
        "the-furnace.exe"
    } else {
        "the-furnace"
    });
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
        // Tarpaulin cleans the workspace, so binaries might not exist during coverage runs.
        // We skip existence check in that case to maintain hermeticity (RE-4).
        if std::env::var("TARPAULIN").is_err() {
            assert!(bin.exists(), "Binary should exist at {:?}", bin);
        }
        assert!(bin.to_string_lossy().contains("forge-cli"));
    }

    #[test]
    fn test_get_the_furnace_bin() {
        let bin = get_the_furnace_bin().expect("Should return a path");
        // Tarpaulin cleans the workspace, so binaries might not exist during coverage runs.
        // We skip existence check in that case to maintain hermeticity (RE-4).
        if std::env::var("TARPAULIN").is_err() {
            assert!(bin.exists(), "Binary should exist at {:?}", bin);
        }
        assert!(bin.to_string_lossy().contains("the-furnace"));
    }

    #[test]
    fn test_serial_lock() {
        let lock = SERIAL_TEST.lock().expect("Should acquire serial lock");
        // Drop lock explicitly or let it go out of scope
        drop(lock);
    }
}
