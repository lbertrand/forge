use anyhow::Result;
use std::path::Path;
use std::process::Stdio;

mod types;
pub use types::{CLIProvider, SpawnConfig};

#[allow(async_fn_in_trait)]
pub trait AgentExecutor: Send + Sync {
    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess>;
    fn args(&self, _config: &SpawnConfig<'_>) -> Vec<String> {
        Vec::new()
    }
}

pub struct AgentProcess {
    pub stdout: Option<Box<dyn tokio::io::AsyncBufRead + Unpin + Send>>,
    pub stderr: Option<Box<dyn tokio::io::AsyncBufRead + Unpin + Send>>,
    pub exit_status: tokio::sync::oneshot::Receiver<Result<std::process::ExitStatus>>,
    pub pgid: Option<i32>,
}

impl AgentProcess {
    /// Kills the entire process group.
    pub fn kill(&self) -> Result<()> {
        if let Some(pgid) = self.pgid {
            forge_core::process_manager::ProcessManager::kill_group(pgid)
        } else {
            Ok(())
        }
    }
}

impl std::fmt::Debug for AgentProcess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentProcess")
            .field("stdout", &self.stdout.as_ref().map(|_| "<stdout>"))
            .field("stderr", &self.stderr.as_ref().map(|_| "<stderr>"))
            .field("exit_status", &"<oneshot_receiver>")
            .finish()
    }
}

/// RealExecutor implements AgentExecutor using tokio::process::Command.
///
/// PRAGMATIC EXCLUSION: This implementation is untestable without spawning real processes
/// and is thus excluded from strict coverage enforcement. Its behavior is verified via
/// integration tests in the effectful shell.
/// SandboxedExecutor implements AgentExecutor using macOS Seatbelt sandboxing (`sandbox-exec`).
pub struct SandboxedExecutor;

impl SandboxedExecutor {
    pub(crate) fn check_isolation(project_root: &Path) -> Result<()> {
        RealExecutor::check_isolation(project_root)
    }

    pub(crate) fn verify_sandbox_enforcement() -> Result<()> {
        if !crate::commands::work::worker::executor::types::is_in_path("sandbox-exec") {
            if RealExecutor::is_test_context() {
                return Ok(());
            }
            anyhow::bail!("sandbox-exec utility not found in PATH");
        }

        let test_profile = "(version 1)\n(deny default)\n(allow process-fork)\n(allow process-exec*)\n(allow file-read* (subpath \"/usr/lib\"))\n(allow file-read* (subpath \"/System/Library\"))\n(allow file-read* (subpath \"/usr/bin\"))\n(allow file-read* (subpath \"/bin\"))\n";

        let output = std::process::Command::new("sandbox-exec")
            .arg("-p")
            .arg(test_profile)
            .arg("touch")
            .arg("/private/var/tmp/sandbox_canary_test")
            .output();

        match output {
            Ok(out) => {
                if out.status.success() {
                    anyhow::bail!("Sandbox enforcement verification failed: canary write succeeded outside the whitelist!");
                } else {
                    Ok(())
                }
            }
            Err(e) => {
                anyhow::bail!("Sandbox enforcement verification failed to run: {}", e);
            }
        }
    }
}

impl AgentExecutor for SandboxedExecutor {
    fn args(&self, config: &SpawnConfig<'_>) -> Vec<String> {
        RealExecutor.args(config)
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        Self::check_isolation(config.project_root)?;
        Self::verify_sandbox_enforcement()?;

        let provider = CLIProvider::discover();

        if let CLIProvider::Gemini(_) = provider {
            let gid = config.global_id.unwrap_or("FORGE");
            println!(
                "[{}] [GOVERNOR] [{}] [WARNING] Gemini CLI is deprecated and will be removed in a future version. Please install Antigravity (agy).",
                crate::commands::work::utils::timestamp(),
                gid
            );
        }

        // Generate the sandbox profile
        let manifest_path = config.project_root.join("forge/registry/manifest.json");
        let manifest = if manifest_path.exists() {
            forge_core::registry::read_manifest(&manifest_path).ok()
        } else {
            None
        };
        let stack_config = manifest.as_ref().and_then(|m| m.config.stack.as_ref());
        let profile_content = forge_core::sandbox::SandboxProfile::generate(
            config.project_root,
            config.workspace_path,
            stack_config,
        )?;

        // Build command using sandbox-exec
        let mut cmd = tokio::process::Command::new("sandbox-exec");
        #[cfg(unix)]
        {
            cmd.process_group(0);
        }

        cmd.kill_on_drop(true)
            .current_dir(config.workspace_path)
            .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase())
            .env("FORGE_ROOT", config.project_root);

        if let Some(gid) = config.global_id {
            cmd.env("FORGE_TASK_SCOPE", gid).env("FORGE_GLOBAL_ID", gid);
        }

        // Parse FORGE_MODEL if set
        if let Ok(model) = std::env::var("FORGE_MODEL") {
            cmd.env("ANTIGRAVITY_MODEL", &model)
                .env("GEMINI_MODEL", &model);
        }

        // Inject sandbox profile
        cmd.arg("-p").arg(&profile_content);
        cmd.arg(provider.bin_path());

        let args = self.args(&config);
        cmd.args(&args);

        if config.is_interactive {
            cmd.stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
        } else {
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        }

        let mut child = cmd.spawn()?;
        let pgid = child.id().map(|id| id as i32);

        if !config.is_interactive
            && let Some(mut stdin) = child.stdin.take()
        {
            let prompt = config.build_prompt(&provider);
            tokio::spawn(async move {
                use tokio::io::AsyncWriteExt;
                let _ = stdin.write_all(prompt.as_bytes()).await;
                let _ = stdin.shutdown().await;
            });
        }

        let stdout = child.stdout.take().map(|s| {
            Box::new(tokio::io::BufReader::new(s))
                as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });
        let stderr = child.stderr.take().map(|s| {
            Box::new(tokio::io::BufReader::new(s))
                as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });

        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let res = child.wait().await.map_err(|e| anyhow::anyhow!(e));
            let _ = tx.send(res);
        });

        Ok(AgentProcess {
            stdout,
            stderr,
            exit_status: rx,
            pgid,
        })
    }
}

pub struct RealExecutor;

impl RealExecutor {
    pub(crate) fn is_test_context() -> bool {
        #[cfg(test)]
        {
            true
        }
        #[cfg(not(test))]
        {
            std::env::var("FORGE_TEST_CONTEXT").is_ok()
                || std::env::var("CARGO_TARGET_TMPDIR").is_ok()
                || std::env::current_exe()
                    .map(|p| {
                        let path_str = p.to_string_lossy();
                        path_str.contains("/deps/") || path_str.contains("test")
                    })
                    .unwrap_or(false)
        }
    }

    pub fn check_isolation(project_root: &Path) -> Result<()> {
        if !Self::is_test_context() {
            return Ok(());
        }

        if let Ok(exe) = std::env::current_exe() {
            let mut curr = exe.parent();
            let mut prod_root = None;
            while let Some(path) = curr {
                if path.join(".git").exists() || path.join("Cargo.toml").exists() {
                    prod_root = Some(path.to_path_buf());
                    break;
                }
                curr = path.parent();
            }

            if let Some(prod_root) = prod_root {
                let canon_prod_root = prod_root.canonicalize().unwrap_or(prod_root);

                let verify_path = |p: &Path| -> Result<()> {
                    let canon_path = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
                    if canon_path == canon_prod_root || canon_path.starts_with(&canon_prod_root) {
                        let temp_dir = std::env::temp_dir()
                            .canonicalize()
                            .unwrap_or_else(|_| std::env::temp_dir());
                        if !canon_path.starts_with(&temp_dir) {
                            return Err(anyhow::anyhow!(
                                "Test isolation violation: FORGE_ROOT ({:?}) is not isolated from production root ({:?})",
                                canon_path,
                                canon_prod_root
                            ));
                        }
                    }
                    Ok(())
                };

                verify_path(project_root)?;

                if let Ok(forge_root_env) = std::env::var("FORGE_ROOT") {
                    verify_path(Path::new(&forge_root_env))?;
                }
            }
        }

        Ok(())
    }
}

impl AgentExecutor for RealExecutor {
    fn args(&self, config: &SpawnConfig<'_>) -> Vec<String> {
        let provider = CLIProvider::discover();
        let mut args = Vec::new();

        // Parse FORGE_MODEL if set
        if let Ok(model) = std::env::var("FORGE_MODEL")
            && let CLIProvider::Gemini(_) = provider
        {
            args.push("-m".to_string());
            args.push(model);
        }

        match provider {
            CLIProvider::Antigravity(_) => {
                args.push("--log-file".to_string());
                args.push("/dev/stderr".to_string());
                args.push("--add-dir".to_string());
                args.push(config.workspace_path.to_str().unwrap().to_string());
                if config.is_interactive {
                    args.push("--prompt-interactive".to_string());
                    args.push(config.build_prompt(&provider));
                } else {
                    args.push("--dangerously-skip-permissions".to_string());
                    if let Ok(timeout) = std::env::var("FORGE_PRINT_TIMEOUT") {
                        args.push("--print-timeout".to_string());
                        args.push(timeout);
                    } else {
                        let minutes = config.timeout_minutes.unwrap_or(60);
                        args.push("--print-timeout".to_string());
                        args.push(format!("{}m", minutes));
                    }
                    args.push("--print".to_string());
                    args.push("-".to_string());
                }
            }
            CLIProvider::Gemini(_) => {
                args.push("--skip-trust".to_string());
                if config.is_interactive {
                    args.push("-i".to_string());
                    args.push(config.build_prompt(&provider));
                } else {
                    args.push("-p".to_string());
                    args.push("-".to_string());
                    args.push("-y".to_string());
                }
            }
        }
        args
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        Self::check_isolation(config.project_root)?;

        let provider = CLIProvider::discover();

        if let CLIProvider::Gemini(_) = provider {
            let gid = config.global_id.unwrap_or("FORGE");
            println!(
                "[{}] [GOVERNOR] [{}] [WARNING] Gemini CLI is deprecated and will be removed in a future version. Please install Antigravity (agy).",
                crate::commands::work::utils::timestamp(),
                gid
            );
        }

        let mut cmd = tokio::process::Command::new(provider.bin_path());
        #[cfg(unix)]
        {
            cmd.process_group(0);
        }

        cmd.kill_on_drop(true)
            .current_dir(config.workspace_path)
            .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase())
            .env("FORGE_ROOT", config.project_root);

        if let Some(gid) = config.global_id {
            cmd.env("FORGE_TASK_SCOPE", gid).env("FORGE_GLOBAL_ID", gid);
        }

        // Parse FORGE_MODEL if set
        if let Ok(model) = std::env::var("FORGE_MODEL") {
            cmd.env("ANTIGRAVITY_MODEL", &model)
                .env("GEMINI_MODEL", &model);
        }

        let args = self.args(&config);
        cmd.args(&args);

        if config.is_interactive {
            cmd.stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
        } else {
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        }

        let mut child = cmd.spawn()?;
        let pgid = child.id().map(|id| id as i32);

        if !config.is_interactive
            && let Some(mut stdin) = child.stdin.take()
        {
            let prompt = config.build_prompt(&provider);
            tokio::spawn(async move {
                use tokio::io::AsyncWriteExt;
                let _ = stdin.write_all(prompt.as_bytes()).await;
                let _ = stdin.shutdown().await;
            });
        }

        let stdout = child.stdout.take().map(|s| {
            Box::new(tokio::io::BufReader::new(s))
                as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });
        let stderr = child.stderr.take().map(|s| {
            Box::new(tokio::io::BufReader::new(s))
                as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });

        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let res = child.wait().await.map_err(|e| anyhow::anyhow!(e));
            let _ = tx.send(res);
        });

        Ok(AgentProcess {
            stdout,
            stderr,
            exit_status: rx,
            pgid,
        })
    }
}

#[cfg(test)]
#[derive(Debug, Clone)]
pub struct OwnedSpawnConfig {
    pub project_root: std::path::PathBuf,
    pub workspace_path: std::path::PathBuf,
    pub task_id: Option<String>,
    pub global_id: Option<String>,
    pub specification_id: Option<String>,
    pub blueprint_id: Option<String>,
    pub persona_name: String,
    pub is_interactive: bool,
    pub extra_instruction: Option<String>,
    pub timeout_minutes: Option<u64>,
}

#[cfg(test)]
impl From<SpawnConfig<'_>> for OwnedSpawnConfig {
    fn from(config: SpawnConfig<'_>) -> Self {
        Self {
            project_root: config.project_root.to_path_buf(),
            workspace_path: config.workspace_path.to_path_buf(),
            task_id: config.task_id.map(|s| s.to_string()),
            global_id: config.global_id.map(|s| s.to_string()),
            specification_id: config.specification_id.map(|s| s.to_string()),
            blueprint_id: config.blueprint_id.map(|s| s.to_string()),
            persona_name: config.persona_name.to_string(),
            is_interactive: config.is_interactive,
            extra_instruction: config.extra_instruction.map(|s| s.to_string()),
            timeout_minutes: config.timeout_minutes,
        }
    }
}

#[cfg(test)]
pub struct MockExecutor {
    pub should_succeed: bool,
    pub error_message: Option<String>,
    pub call_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub delay: Option<std::time::Duration>,
    pub stdout_content: Option<String>,
    pub stderr_content: Option<String>,
    pub spawned_configs: std::sync::Arc<std::sync::Mutex<Vec<OwnedSpawnConfig>>>,
}

#[cfg(test)]
impl MockExecutor {
    pub fn new(should_succeed: bool) -> Self {
        Self {
            should_succeed,
            error_message: None,
            call_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            delay: None,
            stdout_content: None,
            stderr_content: None,
            spawned_configs: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        }
    }

    pub fn with_error(message: &str) -> Self {
        Self {
            should_succeed: false,
            error_message: Some(message.to_string()),
            call_count: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            delay: None,
            stdout_content: None,
            stderr_content: None,
            spawned_configs: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        }
    }

    pub fn with_delay(mut self, delay: std::time::Duration) -> Self {
        self.delay = Some(delay);
        self
    }

    pub fn with_stdout(mut self, content: &str) -> Self {
        self.stdout_content = Some(content.to_string());
        self
    }

    pub fn with_stderr(mut self, content: &str) -> Self {
        self.stderr_content = Some(content.to_string());
        self
    }

    pub fn spawned_configs(&self) -> Vec<OwnedSpawnConfig> {
        self.spawned_configs.lock().unwrap().clone()
    }
}

#[cfg(test)]
impl AgentExecutor for MockExecutor {
    fn args(&self, _config: &SpawnConfig<'_>) -> Vec<String> {
        vec!["--mock".to_string()]
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        self.call_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.spawned_configs.lock().unwrap().push(config.into());

        if let Some(ref msg) = self.error_message {
            return Err(anyhow::anyhow!(msg.clone()));
        }

        let stdout = self.stdout_content.as_ref().map(|c| {
            Box::new(tokio::io::BufReader::new(std::io::Cursor::new(
                c.clone().into_bytes(),
            ))) as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });

        let stderr = self.stderr_content.as_ref().map(|c| {
            Box::new(tokio::io::BufReader::new(std::io::Cursor::new(
                c.clone().into_bytes(),
            ))) as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>
        });

        #[cfg(unix)]
        let exit_status_val = {
            use std::os::unix::process::ExitStatusExt;
            if self.should_succeed {
                std::process::ExitStatus::from_raw(0)
            } else {
                std::process::ExitStatus::from_raw(1)
            }
        };
        #[cfg(windows)]
        let exit_status_val = {
            if self.should_succeed {
                unsafe { std::mem::transmute(0i32) }
            } else {
                unsafe { std::mem::transmute(1i32) }
            }
        };

        let (tx, rx) = tokio::sync::oneshot::channel();
        let delay = self.delay;
        tokio::spawn(async move {
            if let Some(d) = delay {
                tokio::time::sleep(d).await;
            }
            let _ = tx.send(Ok(exit_status_val));
        });

        Ok(AgentProcess {
            stdout,
            stderr,
            exit_status: rx,
            pgid: Some(1234),
        })
    }
}
