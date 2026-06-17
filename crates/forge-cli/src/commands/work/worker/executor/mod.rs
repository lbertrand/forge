use anyhow::Result;
use std::path::Path;
use std::process::Stdio;

mod types;
pub use types::{CLIProvider, SpawnConfig};

mod real;
pub use real::RealExecutor;

#[cfg(test)]
mod mock;
#[cfg(test)]
pub use mock::{MockExecutor, OwnedSpawnConfig};

pub trait AgentExecutor: Send + Sync {
    fn start(
        &self,
        config: SpawnConfig<'_>,
    ) -> impl std::future::Future<Output = Result<AgentProcess>> + Send;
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
                    anyhow::bail!(
                        "Sandbox enforcement verification failed: canary write succeeded outside the whitelist!"
                    );
                } else {
                    Ok(())
                }
            }
            Err(e) => {
                anyhow::bail!("Sandbox enforcement verification failed to run: {}", e);
            }
        }
    }

    pub fn generate_profile(&self, config: &SpawnConfig<'_>) -> Result<String> {
        let manifest_path = config.project_root.join("forge/registry/manifest.json");
        let manifest = if manifest_path.exists() {
            forge_core::registry::read_manifest(&manifest_path, None).ok()
        } else {
            None
        };
        let stack_config = manifest.as_ref().and_then(|m| m.config.stack.as_ref());

        let provider = CLIProvider::discover();
        forge_core::sandbox::SandboxProfile::generate(
            config.project_root,
            config.workspace_path,
            config.persona_name,
            config.global_id,
            stack_config,
            &[provider.bin_path()],
        )
    }
}

impl AgentExecutor for SandboxedExecutor {
    fn args(&self, config: &SpawnConfig<'_>) -> Vec<String> {
        RealExecutor.args(config)
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        if std::env::var("FORGE_SANDBOXED").is_ok() {
            // Fallback to RealExecutor if already sandboxed to avoid nested Seatbelt issues
            return RealExecutor.start(config).await;
        }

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
        let profile_content = self.generate_profile(&config)?;

        // Build command using sandbox-exec
        let mut cmd = tokio::process::Command::new("sandbox-exec");
        #[cfg(unix)]
        {
            cmd.process_group(0);
        }

        cmd.kill_on_drop(true)
            .current_dir(config.workspace_path)
            .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase())
            .env("FORGE_ROOT", config.project_root)
            .env("FORGE_SANDBOXED", "1");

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
