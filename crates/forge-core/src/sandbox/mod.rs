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
mod tests {
    use super::*;

    mod when_initializing_sandboxes {
        use super::*;

        #[test]
        fn should_create_temp_directory() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();
            assert!(path.exists());
            assert!(path.is_dir());
        }

        #[test]
        fn should_initialize_git_repository() -> Result<()> {
            let sandbox = Sandbox::new();
            sandbox.init_git()?;
            assert!(sandbox.root.join(".git").exists());
            Ok(())
        }

        #[test]
        fn should_initialize_registry_with_manifest() -> Result<()> {
            let sandbox = Sandbox::new();
            sandbox.init_registry("TestProject")?;
            assert!(sandbox.exists("forge/registry/manifest.json"));
            let content = sandbox.read_file("forge/registry/manifest.json")?;
            assert!(content.contains("TestProject"));
            Ok(())
        }

        #[tokio::test]
        async fn should_setup_complete_environment_with_git_registry_and_cli_guard() -> Result<()> {
            let sandbox = Sandbox::new();
            let _guard = sandbox.setup_all("FullSetup")?;

            assert!(sandbox.root.join(".git").exists());
            assert!(sandbox.exists("forge/registry/manifest.json"));
            assert_eq!(std::env::var("FORGE_FORCE_CLI").unwrap(), "gemini");

            drop(_guard);
            assert!(std::env::var("FORGE_FORCE_CLI").is_err());

            Ok(())
        }
    }

    mod when_joining_sandbox_paths {
        use super::*;

        #[test]
        fn should_prevent_escaping_sandbox_root() {
            let sandbox = Sandbox::new();

            let result = sandbox.join("../escaped.txt");
            assert!(
                result.is_err(),
                "Should not allow escaping the sandbox root"
            );
        }

        #[test]
        fn should_prevent_absolute_paths_from_escaping() {
            let sandbox = Sandbox::new();
            let result = sandbox.join("/etc/passwd");
            assert!(result.is_err(), "Should not allow absolute paths to escape");
        }

        #[test]
        fn should_resolve_current_directory_components() -> Result<()> {
            let sandbox = Sandbox::new();

            let path = sandbox.join("a/./b")?;

            assert!(path.to_string_lossy().ends_with("a/b"));

            assert!(!path.to_string_lossy().contains("/./"));

            Ok(())
        }
    }

    mod when_writing_files {
        use super::*;

        #[test]
        fn should_jailbox_writes_within_sandbox_root() -> Result<()> {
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
        fn should_provide_correct_write_read_and_existence_helper_functions() -> Result<()> {
            let sandbox = Sandbox::new();

            sandbox.write_file("subdir/hello.txt", "content")?;
            assert!(sandbox.exists("subdir/hello.txt"));
            assert_eq!(sandbox.read_file("subdir/hello.txt")?, "content");

            sandbox.create_dir("new_dir")?;
            assert!(sandbox.exists("new_dir"));

            assert!(!sandbox.exists("nonexistent"));

            Ok(())
        }
    }

    mod when_resolving_forge_root {
        use super::*;

        #[tokio::test]
        async fn should_successfully_locate_existing_root_path() {
            let _guard = crate::test_utils::SERIAL_TEST.lock().await.unwrap();
            let root = Sandbox::forge_root();

            // The resolved root could be a sandbox directory set by a concurrent test in the environment.
            assert!(root.exists());

            // Verify the path-based discovery logic directly using a thread-safe call
            let current = std::env::current_dir().unwrap();
            let real_root =
                crate::workspace::discovery::PathDiscovery::find_forge_root_from(&current)
                    .expect("Should discover forge root from current directory");
            assert!(real_root.join("Cargo.toml").exists());
        }
    }

    mod when_generating_sandbox_profiles {
        use super::*;

        #[test]
        fn should_allow_baseline_access_for_privileged_agents_and_deny_for_non_privileged()
        -> Result<()> {
            let project_root = Path::new("/tmp/test-project");
            let workspace_path = Path::new("/tmp/test-workspace");

            let foreman_profile =
                SandboxProfile::generate(project_root, workspace_path, "foreman", None, None, &[])?;
            // Minimalist strategy allows everything by default
            assert!(foreman_profile.contains("(allow default)"));
            // Baseline should not explicitly block privileged agents
            assert!(
                !foreman_profile
                    .contains("(deny file-write* (subpath \"/tmp/test-project/forge/registry\"))")
            );

            let smith_profile = SandboxProfile::generate(
                project_root,
                workspace_path,
                "smith",
                Some("S0001-B001-T01"),
                None,
                &[],
            )?;
            // Non-privileged agents get explicit writes denied
            assert!(
                smith_profile
                    .contains("(deny file-write* (subpath \"/tmp/test-project/forge/registry\"))")
            );

            Ok(())
        }

        #[test]
        fn should_generate_profile_with_security_and_tool_rules() -> Result<()> {
            use crate::registry::TechnologyStack;

            let project_root = Path::new("/tmp/test-project");
            let workspace_path = Path::new("/tmp/test-workspace");
            let stack = TechnologyStack {
                name: "Rust".to_string(),
                dependencies: vec![],
            };

            let profile = SandboxProfile::generate(
                project_root,
                workspace_path,
                "smith",
                None,
                Some(&stack),
                &[],
            )?;

            assert!(profile.contains("(version 1)"));
            assert!(profile.contains("(allow default)"));
            assert!(profile.contains("(import \"system.sb\")"));

            // Security Enforcement: System Write Blocked
            assert!(profile.contains("(deny file-write* (subpath \"/System\"))"));
            assert!(profile.contains("(deny file-write* (subpath \"/usr\"))"));
            assert!(profile.contains("(deny file-write* (subpath \"/bin\"))"));
            assert!(profile.contains("(deny file-write* (subpath \"/Library\"))"));

            // Security Enforcement: Secrets Blocked
            assert!(
                profile
                    .contains("(deny file-read* file-write* (subpath \"/Users/l.bertrand/.ssh\"))")
                    || profile
                        .contains("(deny file-read* file-write* (subpath \"/var/root/.ssh\"))")
                    || profile.contains(".ssh")
            );
            assert!(profile.contains(".aws"));
            assert!(profile.contains(".gnupg"));

            // Tool Integrity: Permissions
            assert!(profile.contains(
                "(allow file-read* file-write* file-lock (subpath \"/tmp/test-workspace\"))"
            ));
            assert!(profile.contains("(deny network-outbound)"));
            assert!(profile.contains("(allow network-bind)"));
            assert!(profile.contains("(allow network-inbound)"));
            assert!(profile.contains("(allow network-outbound (remote ip \"localhost:*\"))"));
            assert!(profile.contains("(allow network-outbound (remote ip \"*:53\"))"));
            assert!(profile.contains("(allow network-outbound (remote ip \"*:443\"))"));

            // Tool Integrity: Whitelists
            assert!(profile.contains("(allow file-read* (subpath \"/usr/local\"))"));
            assert!(profile.contains("(allow file-read* (subpath \"/opt/homebrew\"))"));
            if let Ok(home) = std::env::var("HOME") {
                assert!(profile.contains(&format!(
                    "(allow file-read* file-write* (subpath \"{}/.gemini\"))",
                    home
                )));
                assert!(profile.contains(&format!(
                    "(allow file-read* file-write* (subpath \"{}/.antigravity\"))",
                    home
                )));
            }

            Ok(())
        }

        #[test]
        fn should_enforce_correct_rule_precedence() -> Result<()> {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/Users/test".to_string());
            let project_root = Path::new(&home).join("test-project");
            let workspace_path = Path::new(&home).join("test-workspace");

            let project_root = project_root.canonicalize().unwrap_or(project_root);
            let workspace_path = workspace_path.canonicalize().unwrap_or(workspace_path);

            let smith_profile = SandboxProfile::generate(
                &project_root,
                &workspace_path,
                "smith",
                Some("S0001-B001-T01"),
                None,
                &[],
            )?;

            let allow_project = format!(
                "(allow file-read* file-lock (subpath \"{}\"))",
                project_root.display()
            );
            let deny_secrets = "(deny file-read* file-write* (subpath"; // Matches .ssh, .aws etc
            let deny_registry = format!(
                "(deny file-write* (subpath \"{}/forge/registry\"))",
                project_root.display()
            );
            let allow_task = format!(
                "(allow file-write* (subpath \"{}/forge/_runtime/workspaces/S0001-B001-T01\"))",
                project_root.display()
            );

            let idx_allow_project = smith_profile
                .find(&allow_project)
                .expect("Should allow project root");
            let idx_deny_secrets = smith_profile
                .find(deny_secrets)
                .expect("Should deny secrets");
            let idx_deny_registry = smith_profile
                .find(&deny_registry)
                .expect("Should deny registry");
            let idx_allow_task = smith_profile
                .find(&allow_task)
                .expect("Should allow task workspace");

            // Rule ordering: Broad Allow < Global Deny < Specific Deny (RBAC) < Specific Re-allow
            assert!(
                idx_allow_project < idx_deny_secrets,
                "Broad project allow MUST come before global secret deny."
            );
            assert!(
                idx_deny_secrets < idx_deny_registry,
                "Global denylist should come before specific RBAC denylist."
            );
            assert!(
                idx_allow_project < idx_deny_registry,
                "Broad project allow MUST come before specific registry deny for last-match-wins to work."
            );
            assert!(
                idx_deny_registry < idx_allow_task,
                "Specific registry deny MUST come before task-specific re-allow."
            );

            Ok(())
        }
    }
}
