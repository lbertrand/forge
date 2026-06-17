use anyhow::{Result, anyhow};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub mod profile;
pub use profile::SandboxProfile;

pub struct Sandbox {
    _temp_dir: tempfile::TempDir,
    root: PathBuf,
}

impl Default for Sandbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Sandbox {
    pub fn new() -> Self {
        let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
        let root = temp_dir
            .path()
            .canonicalize()
            .expect("Failed to canonicalize temp dir");

        crate::workspace::discovery::PathDiscovery::set_thread_root(Some(root.clone()));

        Self {
            _temp_dir: temp_dir,
            root,
        }
    }

    pub fn path(&self) -> PathBuf {
        self.root.clone()
    }

    pub fn join<P: AsRef<Path>>(&self, path: P) -> Result<PathBuf> {
        let joined = self.root.join(path);

        let normalized = joined
            .components()
            .filter(|c| !matches!(c, std::path::Component::CurDir))
            .fold(Vec::new(), |mut acc, component| {
                if let std::path::Component::ParentDir = component {
                    acc.pop();
                } else {
                    acc.push(component);
                }
                acc
            })
            .into_iter()
            .collect::<PathBuf>();

        if normalized.starts_with(&self.root) {
            Ok(normalized)
        } else {
            Err(anyhow!(
                "Path escapes sandbox root: {:?} (root: {:?})",
                normalized,
                self.root
            ))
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

    pub fn forge_root() -> PathBuf {
        crate::workspace::WorkspaceManager::find_forge_root()
    }

    /// Initializes a git repository in the sandbox root.
    /// This is essential to prevent root discovery from leaking to the real project root.
    pub fn init_git(&self) -> Result<()> {
        let output = Command::new("git")
            .arg("init")
            .current_dir(&self.root)
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Failed to init git: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    }

    /// Sets up a minimal forge registry structure with a manifest.json.
    pub fn init_registry(&self, project_name: &str) -> Result<()> {
        let manifest = serde_json::json!({
            "project": project_name,
            "version": "0.1.0",
            "specifications": []
        });

        self.write_file(
            "forge/registry/manifest.json",
            serde_json::to_string_pretty(&manifest)?,
        )?;
        self.write_file("forge/registry/vision.md", "# Vision")?;
        Ok(())
    }

    /// Mocks the Gemini CLI by creating a dummy shell script and setting up environment variables.
    /// Note: This modifies process-wide environment variables, so tests using this must acquire SERIAL_TEST.
    pub fn mock_cli(&self) -> Result<MockCliGuard> {
        let mock_script = self.root.join("mock_gemini.sh");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(
                &mock_script,
                "#!/bin/sh\necho \"Pulse starting...\"\necho \"pulse COMPLETED\"\nexit 0",
            )?;
            let mut perms = fs::metadata(&mock_script)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&mock_script, perms)?;
        }

        #[cfg(windows)]
        {
            fs::write(
                &mock_script,
                "@echo off\necho Pulse starting...\necho pulse COMPLETED\nexit 0",
            )?;
        }

        unsafe {
            std::env::set_var("FORGE_GEMINI_BINARY", &mock_script);
            std::env::set_var("FORGE_FORCE_CLI", "gemini");
            std::env::remove_var("FORGE_AGY_BINARY");
        }

        Ok(MockCliGuard {
            _script_path: mock_script,
        })
    }

    /// Fully prepares a sandbox with git, registry, and mock CLI.
    /// This is the "one-method" setup for integration tests.
    pub fn setup_all(&self, project_name: &str) -> Result<MockCliGuard> {
        self.init_git()?;
        self.init_registry(project_name)?;
        self.mock_cli()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        crate::workspace::discovery::PathDiscovery::set_thread_root(None);
    }
}

/// A RAII guard that cleans up mock environment variables when dropped.
pub struct MockCliGuard {
    _script_path: PathBuf,
}

impl Drop for MockCliGuard {
    fn drop(&mut self) {
        unsafe {
            std::env::remove_var("FORGE_GEMINI_BINARY");
            std::env::remove_var("FORGE_FORCE_CLI");
        }
    }
}

#[cfg(test)]
mod tests;
