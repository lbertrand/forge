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
        // If it treats absolute path as relative to root, it might be OK, 
        // but usually we want to prevent it or strictly jailbox it.
        // My current implementation: joined = self.path().join("/etc/passwd") 
        // on Unix makes it /etc/passwd.
        // components.pop() will not work for absolute paths as expected if it's just /etc/passwd.
        
        assert!(result.is_err(), "Should not allow absolute paths or should jailbox them");
    }
}
