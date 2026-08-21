use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub trait FileSystem: Send + Sync {
    fn read_to_string(&self, path: &Path) -> Result<String>;
    fn write(&self, path: &Path, content: &str) -> Result<()>;
    fn exists(&self, path: &Path) -> bool;
    fn remove_file(&self, path: &Path) -> Result<()>;
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RealFileSystem;

impl FileSystem for RealFileSystem {
    fn read_to_string(&self, path: &Path) -> Result<String> {
        Ok(std::fs::read_to_string(path)?)
    }

    fn write(&self, path: &Path, content: &str) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        std::fs::remove_file(path)?;
        Ok(())
    }
}

#[derive(Default, Debug)]
pub struct MemoryFileSystem {
    files: Mutex<HashMap<PathBuf, String>>,
}

impl MemoryFileSystem {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_file(self, path: impl AsRef<Path>, content: &str) -> Self {
        self.files
            .lock()
            .unwrap()
            .insert(path.as_ref().to_path_buf(), content.to_string());
        self
    }

    pub fn list_files(&self) -> Vec<PathBuf> {
        self.files.lock().unwrap().keys().cloned().collect()
    }

    pub fn create_dir_all(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
}

impl FileSystem for MemoryFileSystem {
    fn read_to_string(&self, path: &Path) -> Result<String> {
        let guard = self.files.lock().unwrap();
        guard
            .get(path)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("File not found in MemoryFileSystem: {path:?}"))
    }

    fn write(&self, path: &Path, content: &str) -> Result<()> {
        let mut guard = self.files.lock().unwrap();
        guard.insert(path.to_path_buf(), content.to_string());
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        let guard = self.files.lock().unwrap();
        guard.contains_key(path)
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        let mut guard = self.files.lock().unwrap();
        guard.remove(path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_real_file_system_lifecycle() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("sub/test.txt");
        let fs = RealFileSystem;

        assert!(!fs.exists(&file_path));
        fs.write(&file_path, "hello world").unwrap();
        assert!(fs.exists(&file_path));
        assert_eq!(fs.read_to_string(&file_path).unwrap(), "hello world");
        fs.remove_file(&file_path).unwrap();
        assert!(!fs.exists(&file_path));
    }

    #[test]
    fn test_memory_file_system_lifecycle() {
        let fs = MemoryFileSystem::new();
        let file_path = Path::new("virtual/test.txt");

        assert!(!fs.exists(file_path));
        fs.write(file_path, "in memory").unwrap();
        assert!(fs.exists(file_path));
        assert_eq!(fs.read_to_string(file_path).unwrap(), "in memory");
        fs.remove_file(file_path).unwrap();
        assert!(!fs.exists(file_path));
    }
}
