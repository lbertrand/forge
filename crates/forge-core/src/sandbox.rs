use std::path::PathBuf;

pub struct Sandbox {
    #[allow(dead_code)]
    temp_dir: tempfile::TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
        Self { temp_dir }
    }

    pub fn path(&self) -> PathBuf {
        self.temp_dir.path().to_path_buf()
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
}
