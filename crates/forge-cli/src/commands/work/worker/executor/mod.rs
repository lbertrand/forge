use anyhow::Result;
use std::path::Path;
use std::process::Stdio;

mod types;
pub use types::{CLIProvider, SpawnConfig};

mod real;
pub use real::RealExecutor;

#[cfg(any(test, feature = "test-support"))]
mod mock;
#[cfg(any(test, feature = "test-support"))]
pub use mock::{MockExecutor, OwnedSpawnConfig};

/// Resolves which model a spawn should use.
///
/// A model pinned on the config wins outright; otherwise the persona matrix is
/// consulted, which may reach the CLI through `quota_provider`. Taking the
/// provider as an argument keeps that reachable from tests without a real CLI.
pub(crate) fn resolve_model(
    config: &SpawnConfig<'_>,
    bin_path: &str,
    quota_provider: &dyn forge_core::pure::model_resolution::ModelQuotaProvider,
) -> Option<String> {
    if let Some(model) = config.model {
        return Some(model.to_string());
    }

    let runtime_dir = config.project_root.join("forge/_runtime");
    if let Some(model) =
        forge_core::pure::model_resolution::PersonaMatrix::read_from_file(&runtime_dir)
            .and_then(|matrix| matrix.get(config.persona_name).map(|c| c.model.clone()))
    {
        return Some(model);
    }

    let matrix = forge_core::pure::model_resolution::resolve_or_reclassify_matrix(
        &runtime_dir,
        bin_path,
        quota_provider,
    );
    matrix.get(config.persona_name).map(|c| c.model.clone())
}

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
        if cfg!(test) {
            return Ok(());
        }
        if !crate::commands::work::worker::executor::types::is_in_path("sandbox-exec") {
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
                }
                Ok(())
            }
            Err(e) => {
                anyhow::bail!("Sandbox enforcement verification failed to run: {e}");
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

        let provider = CLIProvider::discover_from_root(config.project_root);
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

impl SandboxedExecutor {
    /// Same as [`AgentExecutor::args`], with the quota provider injected.
    pub fn args_with_provider(
        &self,
        config: &SpawnConfig<'_>,
        quota_provider: &dyn forge_core::pure::model_resolution::ModelQuotaProvider,
    ) -> Vec<String> {
        RealExecutor.args_with_provider(config, quota_provider)
    }
}

impl AgentExecutor for SandboxedExecutor {
    fn args(&self, config: &SpawnConfig<'_>) -> Vec<String> {
        RealExecutor.args(config)
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        if config.is_interactive {
            // Fallback to RealExecutor for interactive sessions to ensure direct TTY control
            return RealExecutor.start(config).await;
        }

        Self::check_isolation(config.project_root)?;
        Self::verify_sandbox_enforcement()?;

        let provider = CLIProvider::discover_from_root(config.project_root);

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

        if let Ok(home) = std::env::var("HOME") {
            let gemini_dir = std::path::Path::new(&home).join(".gemini/antigravity-cli");
            cmd.env("GEMINI_DIR", gemini_dir);
        }

        if let Some(gid) = config.global_id {
            cmd.env("FORGE_TASK_SCOPE", gid).env("FORGE_GLOBAL_ID", gid);
        }

        // This path already spawns sandbox-exec against the real CLI, so the
        // production provider is the only sensible choice here.
        let resolved_model = resolve_model(
            &config,
            provider.bin_path(),
            &forge_core::pure::model_resolution::CLIModelQuotaProvider,
        );

        if let Some(model) = resolved_model {
            cmd.env("ANTIGRAVITY_MODEL", model);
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
