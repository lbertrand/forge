use anyhow::{Result, anyhow};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Sandbox {
    #[allow(dead_code)]
    temp_dir: tempfile::TempDir,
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
        unsafe {
            std::env::set_var("FORGE_ROOT", &root);
        }
        Self { temp_dir, root }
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
        unsafe {
            std::env::remove_var("FORGE_ROOT");
        }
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

pub struct SandboxProfile;

impl SandboxProfile {
    pub fn generate(
        project_root: &Path,
        workspace_path: &Path,
        persona_name: &str,
        global_id: Option<&str>,
        stack_config: Option<&crate::registry::TechnologyStack>,
        extra_binaries: &[&str],
    ) -> Result<String> {
        let mut profile = String::new();
        profile.push_str("(version 1)\n");
        profile.push_str("(deny default)\n");
        profile.push_str("(import \"system.sb\")\n\n");

        // Allow read/write in workspace
        let workspace_str = workspace_path
            .to_str()
            .ok_or_else(|| anyhow!("Invalid workspace path encoding"))?;

        profile.push_str(&format!(
            "(allow file-read* (subpath \"{}\"))\n",
            workspace_str
        ));
        profile.push_str(&format!(
            "(allow file-write* (subpath \"{}\"))\n\n",
            workspace_str
        ));

        // Allow read-only in project root
        let project_str = project_root
            .to_str()
            .ok_or_else(|| anyhow!("Invalid project root encoding"))?;
        profile.push_str(&format!(
            "(allow file-read* (subpath \"{}\"))\n\n",
            project_str
        ));

        // Role-Based Access Control
        profile.push_str(";; Role-Based Access Control\n");
        let persona = persona_name.to_lowercase();
        match persona.as_str() {
            "foreman" | "planner" | "analyst" | "chief" | "governor" | "integrator" => {
                profile.push_str(";; Privileged access to Registry and Runtime\n");
                profile.push_str(&format!(
                    "(allow file-write* (subpath \"{}/forge/registry\"))\n",
                    project_str
                ));
                profile.push_str(&format!(
                    "(allow file-write* (subpath \"{}/forge/_runtime\"))\n",
                    project_str
                ));
                profile.push_str(&format!(
                    "(allow file-write* (subpath \"{}/forge/archives\"))\n",
                    project_str
                ));
            }
            _ => {
                // All agents need write access to their specific task runtime directory
                if let Some(gid) = global_id {
                    profile.push_str(";; Access to specific task runtime\n");
                    profile.push_str(&format!(
                        "(allow file-write* (subpath \"{}/forge/_runtime/tasks/{}\"))\n",
                        project_str, gid
                    ));
                    profile.push_str(&format!(
                        "(allow file-write* (subpath \"{}/forge/archives/{}\"))\n",
                        project_str, gid
                    ));
                }
            }
        }
        profile.push_str("\n");

        // Task run and shared runtime metadata writes for all agents (lock/usage files and audit log)
        profile.push_str(";; Shared runtime writes\n");
        let furnace_usage = project_root.join("forge/_runtime/furnace.usage");
        if let Some(s) = furnace_usage.to_str() {
            profile.push_str(&format!("(allow file-write* (literal \"{}\"))\n", s));
        }

        let furnace_lock = project_root.join("forge/_runtime/furnace.lock");
        if let Some(s) = furnace_lock.to_str() {
            profile.push_str(&format!("(allow file-write* (literal \"{}\"))\n", s));
        }

        let audit_dir = project_root.join("forge/_runtime/audit");
        if let Some(s) = audit_dir.to_str() {
            profile.push_str(&format!("(allow file-write* (subpath \"{}\"))\n", s));
        }
        profile.push_str("\n");

        // Allow read-metadata on workspace and project parent directories to support path resolution
        profile.push_str(";; Parent directory metadata access\n");
        profile.push_str("(allow file-read-metadata (literal \"/\"))\n");
        let mut current = workspace_path;
        while let Some(parent) = current.parent() {
            if let Some(parent_str) = parent.to_str() {
                if !parent_str.is_empty() && parent_str != "/" {
                    profile.push_str(&format!(
                        "(allow file-read-metadata (literal \"{}\"))\n",
                        parent_str
                    ));
                }
            }
            current = parent;
        }

        let mut current = project_root;
        while let Some(parent) = current.parent() {
            if let Some(parent_str) = parent.to_str() {
                if !parent_str.is_empty() && parent_str != "/" {
                    profile.push_str(&format!(
                        "(allow file-read-metadata (literal \"{}\"))\n",
                        parent_str
                    ));
                }
            }
            current = parent;
        }
        profile.push_str("\n");

        // Whitelist CLI tool configuration directories in HOME if they exist (allow both read and write)
        if let Ok(home) = std::env::var("HOME") {
            let home_path = Path::new(&home);
            let gemini_dir = home_path.join(".gemini");
            if gemini_dir.exists() {
                if let Some(s) = gemini_dir.to_str() {
                    profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", s));
                    profile.push_str(&format!("(allow file-write* (subpath \"{}\"))\n", s));
                }
            }
            let agy_dir = home_path.join(".antigravity");
            if agy_dir.exists() {
                if let Some(s) = agy_dir.to_str() {
                    profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", s));
                    profile.push_str(&format!("(allow file-write* (subpath \"{}\"))\n", s));
                }
            }
            let dotfiles_dir = home_path.join(".dotfiles");
            if dotfiles_dir.exists() {
                if let Some(s) = dotfiles_dir.to_str() {
                    profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", s));
                }
            }
        }

        // Essential system runtimes on macOS
        profile.push_str(";; Essential system runtimes\n");
        profile.push_str("(allow file-read* (subpath \"/usr/lib\"))\n");
        profile.push_str("(allow file-read* (subpath \"/usr/bin\"))\n");
        profile.push_str("(allow file-read* (subpath \"/bin\"))\n");
        profile.push_str("(allow file-read* (subpath \"/System/Library\"))\n");
        profile.push_str("(allow file-read* (subpath \"/Library\"))\n");
        profile.push_str("(allow file-read* (subpath \"/usr/share\"))\n");
        profile.push_str("(allow file-read* (subpath \"/private/var\"))\n");
        profile.push_str("(allow file-read* (subpath \"/dev\"))\n");
        if Path::new("/System/Cryptexes").exists() {
            profile.push_str("(allow file-read* (subpath \"/System/Cryptexes\"))\n");
        }
        if Path::new("/System/Volumes/Preboot/Cryptexes").exists() {
            profile.push_str("(allow file-read* (subpath \"/System/Volumes/Preboot/Cryptexes\"))\n");
        }
        if Path::new("/private/etc").exists() {
            profile.push_str("(allow file-read* (subpath \"/private/etc\"))\n");
            profile.push_str("(allow file-read* (literal \"/etc\"))\n");
        }
        if Path::new("/opt").exists() {
            profile.push_str("(allow file-read* (subpath \"/opt\"))\n");
        }
        if Path::new("/usr/local").exists() {
            profile.push_str("(allow file-read* (subpath \"/usr/local\"))\n");
        }
        profile.push_str("(allow sysctl-read)\n\n");

        // Allow writing to temporary directories (essential for many tools/tests)
        profile.push_str(";; Temporary directories\n");
        profile.push_str("(allow file-write* (subpath \"/private/var/folders\"))\n");
        profile.push_str("(allow file-write* (subpath \"/private/var/tmp\"))\n");
        profile.push_str("(allow file-write* (subpath \"/tmp\"))\n\n");

        profile.push_str("(allow file-write-data (subpath \"/dev\"))\n"); // For /dev/null, etc.

        // Process control
        profile.push_str(";; Process control\n");
        profile.push_str("(allow process-fork)\n");
        profile.push_str("(allow process-exec*)\n");
        profile.push_str("(allow signal)\n\n");

        // Whitelist temporary directories for read/write
        profile.push_str(";; Temporary directories access\n");
        if let Ok(tmpdir) = std::env::var("TMPDIR") {
            profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", tmpdir));
            profile.push_str(&format!("(allow file-write* (subpath \"{}\"))\n", tmpdir));
        }
        profile.push_str("(allow file-read* (subpath \"/private/var/tmp\"))\n");
        profile.push_str("(allow file-write* (subpath \"/private/var/tmp\"))\n");
        profile.push_str("(allow file-read* (subpath \"/private/tmp\"))\n");
        profile.push_str("(allow file-write* (subpath \"/private/tmp\"))\n");
        profile.push_str("(allow file-read* (literal \"/tmp\"))\n");
        profile.push_str("(allow file-write* (literal \"/tmp\"))\n\n");

        // Network isolation
        profile.push_str(";; Network outbound and bind rules\n");
        profile.push_str("(allow network-outbound (literal \"/private/var/run/syslog\"))\n");
        profile.push_str("(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:53\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"*:443\"))\n");
        profile.push_str("(allow network-outbound (remote ip \"localhost:*\"))\n");
        profile.push_str("(allow network-bind (local ip \"localhost:*\"))\n");
        profile.push_str("(allow network-bind (local ip \"*:*\"))\n");
        profile.push_str("(allow network-inbound (local ip \"localhost:*\"))\n");
        profile.push_str("(allow network-inbound (local ip \"*:*\"))\n");
        profile.push_str("(allow mach-lookup (global-name \"com.apple.SystemConfiguration.DNSConfiguration\"))\n");
        profile.push_str("(allow system-socket)\n\n");

        // Whitelist extra binaries (e.g. CLI provider)
        if !extra_binaries.is_empty() {
            profile.push_str(";; Extra binaries\n");
            for bin in extra_binaries {
                if let Some(path) = Self::resolve_command_path(bin) {
                    let path_str = path
                        .to_str()
                        .ok_or_else(|| anyhow!("Invalid path encoding for extra binary"))?;
                    profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", path_str));

                    // Attempt canonicalized path if it differs
                    let mut canon_path = None;
                    if let Ok(canon) = path.canonicalize() {
                        let canon_str = canon
                            .to_str()
                            .ok_or_else(|| anyhow!("Invalid canonicalized path encoding"))?;
                        if canon_str != path_str {
                            profile.push_str(&format!(
                                "(allow file-read* (literal \"{}\"))\n",
                                canon_str
                            ));
                            canon_path = Some(canon);
                        }
                    }

                    // Standard prefix layout check: if binary parent is 'bin', allow read on the grandparent subtree
                    let path_to_inspect = canon_path.as_ref().unwrap_or(&path);
                    if let Some(parent) = path_to_inspect.parent() {
                        if parent.file_name().and_then(|n| n.to_str()) == Some("bin") {
                            if let Some(prefix) = parent.parent() {
                                if let Some(prefix_str) = prefix.to_str() {
                                    profile.push_str(&format!(
                                        "(allow file-read* (subpath \"{}\"))\n",
                                        prefix_str
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", bin));
                }
            }
        }

        // Process stack_config dependencies
        if let Some(stack) = stack_config {
            profile.push_str(&format!(";; Stack: {}\n", stack.name));
            for dep in &stack.dependencies {
                if let Some(path) = Self::resolve_command_path(&dep.cmd) {
                    let path_str = path
                        .to_str()
                        .ok_or_else(|| anyhow!("Invalid path encoding for dependency command"))?;

                    profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", path_str));

                    // Attempt canonicalized path if it differs
                    if let Ok(canon) = path.canonicalize() {
                        let canon_str = canon
                            .to_str()
                            .ok_or_else(|| anyhow!("Invalid canonicalized path encoding"))?;
                        if canon_str != path_str {
                            profile.push_str(&format!(
                                "(allow file-read* (literal \"{}\"))\n",
                                canon_str
                            ));
                        }
                    }
                } else {
                    // Fallback: If not found on the system (e.g. in test envs), whitelist the path as literal anyway
                    profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", dep.cmd));
                }
            }
        }

        Ok(profile)
    }

    fn resolve_command_path(cmd: &str) -> Option<PathBuf> {
        let path_buf = PathBuf::from(cmd);
        if path_buf.is_absolute() {
            return Some(path_buf);
        }
        if let Some(paths) = std::env::var_os("PATH") {
            for path in std::env::split_paths(&paths) {
                let candidate = path.join(cmd);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_profile_role_based_access() -> Result<()> {
        let project_root = Path::new("/tmp/test-project");
        let workspace_path = Path::new("/tmp/test-workspace");

        // Foreman should have privileged write access
        let foreman_profile = SandboxProfile::generate(project_root, workspace_path, "foreman", None, None, &[])?;
        assert!(foreman_profile.contains("(allow file-write* (subpath \"/tmp/test-project/forge/registry\"))"));
        assert!(foreman_profile.contains("(allow file-write* (subpath \"/tmp/test-project/forge/_runtime\"))"));

        // Smith should NOT have privileged write access by default, but should have task-specific access
        let smith_profile = SandboxProfile::generate(project_root, workspace_path, "smith", Some("S0001-B001-T01"), None, &[])?;
        assert!(!smith_profile.contains("(allow file-write* (subpath \"/tmp/test-project/forge/registry\"))"));
        assert!(smith_profile.contains("(allow file-write* (subpath \"/tmp/test-project/forge/_runtime/tasks/S0001-B001-T01\"))"));

        Ok(())
    }

    #[test]
    fn test_sandbox_creates_temp_dir() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();
        assert!(path.exists());
        assert!(path.is_dir());
    }

    #[test]
    fn test_sandbox_init_git() -> Result<()> {
        let sandbox = Sandbox::new();
        sandbox.init_git()?;
        assert!(sandbox.root.join(".git").exists());
        Ok(())
    }

    #[test]
    fn test_sandbox_init_registry() -> Result<()> {
        let sandbox = Sandbox::new();
        sandbox.init_registry("TestProject")?;
        assert!(sandbox.exists("forge/registry/manifest.json"));
        let content = sandbox.read_file("forge/registry/manifest.json")?;
        assert!(content.contains("TestProject"));
        Ok(())
    }

    #[tokio::test]
    async fn test_sandbox_setup_all() -> Result<()> {
        let sandbox = Sandbox::new();
        let _guard = sandbox.setup_all("FullSetup")?;

        assert!(sandbox.root.join(".git").exists());
        assert!(sandbox.exists("forge/registry/manifest.json"));
        assert_eq!(std::env::var("FORGE_FORCE_CLI").unwrap(), "gemini");

        drop(_guard);
        assert!(std::env::var("FORGE_FORCE_CLI").is_err());

        Ok(())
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
        assert!(
            result.is_err(),
            "Should not allow escaping the sandbox root"
        );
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

    fn test_sandbox_curdir_component() -> Result<()> {
        let sandbox = Sandbox::new();

        let path = sandbox.join("a/./b")?;

        assert!(path.to_string_lossy().ends_with("a/b"));

        assert!(!path.to_string_lossy().contains("/./"));

        Ok(())
    }

    #[tokio::test]
    async fn test_sandbox_forge_root() {
        let _guard = crate::test_utils::SERIAL_TEST.lock().await.unwrap();
        let root = Sandbox::forge_root();

        // The resolved root could be a sandbox directory set by a concurrent test in the environment.
        assert!(root.exists());

        // Verify the path-based discovery logic directly using a thread-safe call
        let current = std::env::current_dir().unwrap();
        let real_root = crate::workspace::discovery::PathDiscovery::find_forge_root_from(&current)
            .expect("Should discover forge root from current directory");
        assert!(real_root.join("Cargo.toml").exists());
    }

    #[test]
    fn test_sandbox_profile_generation() -> Result<()> {
        use crate::registry::{StackDependency, TechnologyStack};

        let project_root = Path::new("/tmp/test-project");
        let workspace_path = Path::new("/tmp/test-workspace");
        let python_dep = StackDependency {
            name: "python3".to_string(),
            cmd: "python3".to_string(),
            args: vec![],
        };
        let stack = TechnologyStack {
            name: "Python".to_string(),
            dependencies: vec![python_dep],
        };

        let profile = SandboxProfile::generate(project_root, workspace_path, "smith", None, Some(&stack), &[])?;

        assert!(profile.contains("(version 1)"));
        assert!(profile.contains("(deny default)"));
        assert!(profile.contains("(allow file-write* (subpath \"/tmp/test-workspace\"))"));
        assert!(profile.contains("(allow file-read* (subpath \"/tmp/test-workspace\"))"));
        assert!(profile.contains("(allow file-read* (subpath \"/tmp/test-project\"))"));
        assert!(profile.contains("(allow file-read* (subpath \"/usr/bin\"))"));
        assert!(profile.contains("(allow file-read* (subpath \"/bin\"))"));
        assert!(profile.contains("(allow process-fork)"));
        assert!(profile.contains("(allow process-exec*)"));
        assert!(profile.contains("(allow network-outbound (remote ip \"*:443\"))"));

        // Let's verify that a custom absolute command is whitelisted literally
        let custom_dep = StackDependency {
            name: "custom_cmd".to_string(),
            cmd: "/usr/local/bin/custom_cmd".to_string(),
            args: vec![],
        };
        let custom_stack = TechnologyStack {
            name: "Custom Stack".to_string(),
            dependencies: vec![custom_dep],
        };
        let custom_profile =
            SandboxProfile::generate(project_root, workspace_path, "smith", None, Some(&custom_stack), &[])?;
        assert!(
            custom_profile.contains("(allow file-read* (literal \"/usr/local/bin/custom_cmd\"))")
        );

        Ok(())
    }
}
