use std::path::{Path, PathBuf};
use anyhow::{anyhow, Result};

pub struct Sandbox {
    #[allow(dead_code)]
    temp_dir: tempfile::TempDir,
    root: PathBuf,
}

impl Sandbox {
    pub fn new() -> Self {
        let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
        let root = temp_dir.path().canonicalize().expect("Failed to canonicalize temp dir");
        Self { temp_dir, root }
    }

    pub fn path(&self) -> PathBuf {
        self.root.clone()
    }

    pub fn join<P: AsRef<Path>>(&self, path: P) -> Result<PathBuf> {
        let joined = self.root.join(path);
        
        let mut components = Vec::new();
        for component in joined.components() {
            match component {
                std::path::Component::ParentDir => {
                    components.pop();
                }
                std::path::Component::CurDir => {}
                c => components.push(c),
            }
        }
        
        let normalized: PathBuf = components.into_iter().collect();
        
        if normalized.starts_with(&self.root) {
            Ok(normalized)
        } else {
            Err(anyhow!("Path escapes sandbox root: {:?} (root: {:?})", normalized, self.root))
        }
    }

    pub fn write_file<P: AsRef<Path>, C: AsRef<[u8]>>(&self, path: P, content: C) -> Result<()> {
        let full_path = self.join(path)?;
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(full_path, content)?;
        Ok(())
    }

    pub fn read_file<P: AsRef<Path>>(&self, path: P) -> Result<String> {
        let full_path = self.join(path)?;
        Ok(std::fs::read_to_string(full_path)?)
    }

    pub fn create_dir<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let full_path = self.join(path)?;
        std::fs::create_dir_all(full_path)?;
        Ok(())
    }

    pub fn exists<P: AsRef<Path>>(&self, path: P) -> bool {
        self.join(path).map(|p| p.exists()).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_creates_temp_dir() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();
        assert!(path.exists());
        assert!(path.is_dir());
    }

    #[test]
    fn test_sandbox_file_writing_is_jailboxed() -> Result<()> {
        let sandbox = Sandbox::new();
        let file_path = sandbox.join("test.txt")?;
        std::fs::write(&file_path, "hello").expect("Failed to write file");
        
        assert!(file_path.exists());
        assert_eq!(std::fs::read_to_string(&file_path).unwrap(), "hello");
        
        // Ensure it's not in the current working directory
        let cwd_file = std::path::Path::new("test.txt");
        assert!(!cwd_file.exists(), "File should not exist in CWD");
        Ok(())
    }

    #[test]
    fn test_sandbox_prevent_escaping() {
        let sandbox = Sandbox::new();
        
        let result = sandbox.join("../escaped.txt");
        assert!(result.is_err(), "Should not allow escaping the sandbox root");
    }

    #[test]
    fn test_sandbox_absolute_path_prevention() {
        let sandbox = Sandbox::new();
        let result = sandbox.join("/etc/passwd");
        assert!(result.is_err(), "Should not allow absolute paths to escape");
    }

    #[test]
    fn test_sandbox_helpers() -> Result<()> {
        let sandbox = Sandbox::new();
        
        sandbox.write_file("subdir/hello.txt", "content")?;
        assert!(sandbox.exists("subdir/hello.txt"));
        assert_eq!(sandbox.read_file("subdir/hello.txt")?, "content");
        
        sandbox.create_dir("new_dir")?;
        assert!(sandbox.exists("new_dir"));
        
        assert!(!sandbox.exists("nonexistent"));
        
        Ok(())
    }

    #[test]
    fn test_sandbox_helpers_prevent_escaping() {
        let sandbox = Sandbox::new();
        
        assert!(sandbox.write_file("../escaped.txt", "content").is_err());
        assert!(sandbox.read_file("../escaped.txt").is_err());
        assert!(sandbox.create_dir("../escaped_dir").is_err());
    }
}