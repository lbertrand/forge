use anyhow::Result;
use fs2::FileExt;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) fn get_thread_lock(path: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let locks = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut locks = locks.lock().unwrap();
    locks
        .entry(path.to_path_buf())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

pub struct AtomicTransaction<'a> {
    path: &'a Path,
}

impl<'a> AtomicTransaction<'a> {
    pub fn new(path: &'a Path) -> Self {
        Self { path }
    }

    pub fn execute<D, T, F>(&self, f: F) -> Result<T>
    where
        D: Serialize + DeserializeOwned + Default,
        F: FnOnce(&mut D) -> Result<T>,
    {
        let toon_path = self.path.with_extension("toon");
        let json_path = self.path.with_extension("json");

        let (actual_path, is_toon) = if toon_path.exists() {
            (toon_path, true)
        } else if json_path.exists() {
            (json_path, false)
        } else if self.path.exists() {
            let is_toon = self.path.extension().and_then(|s| s.to_str()) == Some("toon");
            (self.path.to_path_buf(), is_toon)
        } else {
            // New file. Honor the provided extension if it's json. Otherwise prefer TOON.
            if self.path.extension().and_then(|s| s.to_str()) == Some("json") {
                (json_path, false)
            } else {
                (toon_path, true)
            }
        };

        // Thread-level synchronization using the TOON path as the canonical lock key
        let lock = get_thread_lock(&self.path.with_extension("toon"));
        let _guard = lock.lock().unwrap();

        // Process-level synchronization
        #[allow(clippy::suspicious_open_options)]
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&actual_path)?;

        file.lock_exclusive()?;

        let mut content = String::new();
        let mut f_read = &file;
        f_read.read_to_string(&mut content)?;

        let mut data: D = if content.trim().is_empty() {
            D::default()
        } else if is_toon {
            toon_format::decode_default(&content)?
        } else {
            serde_json::from_str(&content)?
        };

        let result = f(&mut data)?;

        file.set_len(0)?;
        let mut f_write = &file;
        f_write.seek(SeekFrom::Start(0))?;
        if is_toon {
            let encoded = toon_format::encode_default(&data)?;
            f_write.write_all(encoded.as_bytes())?;
        } else {
            serde_json::to_writer_pretty(&mut f_write, &data)?;
            writeln!(&mut f_write)?;
        }
        file.sync_all()?;

        file.unlock()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use tempfile::NamedTempFile;

    #[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
    struct TestData {
        name: String,
    }

    #[test]
    fn test_atomic_transaction_success() {
        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        tx.execute(|d: &mut TestData| {
            d.name = "updated".to_string();
            Ok(())
        })
        .unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let updated: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(updated.name, "updated");
    }

    #[test]
    fn test_atomic_transaction_concurrent() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let path = file.path().to_path_buf();
        let barrier = Arc::new(Barrier::new(2));
        let b1 = barrier.clone();
        let b2 = barrier.clone();

        let p1 = path.clone();
        let handle = thread::spawn(move || {
            let tx = AtomicTransaction::new(&p1);
            tx.execute(|m: &mut TestData| {
                m.name = "Thread 1".to_string();
                b1.wait(); // Wait for thread 2 to reach the lock
                std::thread::sleep(std::time::Duration::from_millis(50));
                Ok(())
            })
            .unwrap();
        });

        b2.wait(); // Wait for thread 1 to have the lock
        let tx = AtomicTransaction::new(&path);
        // This should block until thread 1 is done
        tx.execute(|m: &mut TestData| {
            assert_eq!(m.name, "Thread 1");
            m.name = "Thread 2".to_string();
            Ok(())
        })
        .unwrap();

        handle.join().unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let final_data: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data.name, "Thread 2");
    }

    #[test]
    fn test_atomic_transaction_closure_error() {
        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let tx = AtomicTransaction::new(file.path());
        let result: Result<()> = tx.execute(|m: &mut TestData| {
            m.name = "Should not be saved".to_string();
            Err(anyhow::anyhow!("Closure failed"))
        });

        assert!(result.is_err());
        let content = std::fs::read_to_string(file.path()).unwrap();
        let final_data: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data.name, "initial");
    }

    #[test]
    fn test_atomic_transaction_process_locking() {
        use std::fs::OpenOptions;
        use std::sync::{Arc, Barrier};
        use std::thread;

        let file = NamedTempFile::new().unwrap();
        let data = TestData {
            name: "initial".to_string(),
        };
        std::fs::write(file.path(), serde_json::to_string(&data).unwrap()).unwrap();

        let path = file.path().to_path_buf();
        let barrier = Arc::new(Barrier::new(2));
        let b1 = barrier.clone();
        let b2 = barrier.clone();

        let p1 = path.clone();
        let handle = thread::spawn(move || {
            // Bypass the thread-level lock by opening the file directly
            let f = OpenOptions::new().read(true).write(true).open(&p1).unwrap();
            f.lock_exclusive().unwrap();

            b1.wait(); // Signal that we have the file lock
            std::thread::sleep(std::time::Duration::from_millis(100));
            // Data shouldn't have changed yet
            f.unlock().unwrap();
        });

        b2.wait(); // Wait for thread 1 to have the file lock

        let tx = AtomicTransaction::new(&path);
        // This should block until thread 1 releases the file lock
        tx.execute(|m: &mut TestData| {
            m.name = "Updated by process lock test".to_string();
            Ok(())
        })
        .unwrap();

        handle.join().unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let final_data: TestData = serde_json::from_str(&content).unwrap();
        assert_eq!(final_data.name, "Updated by process lock test");
    }

    #[test]
    fn test_atomic_transaction_corrupt_json() {
        let file = NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "INVALID JSON").unwrap();

        let tx = AtomicTransaction::new(file.path());
        let result = tx.execute(|_: &mut TestData| Ok(()));
        assert!(result.is_err());
    }

    #[test]
    fn test_atomic_transaction_empty_file() {
        let file = NamedTempFile::new().unwrap();
        // File is empty

        let tx = AtomicTransaction::new(file.path());
        tx.execute(|d: &mut TestData| {
            d.name = "from empty".to_string();
            Ok(())
        })
        .unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        assert!(content.contains("from empty"));
    }
}
