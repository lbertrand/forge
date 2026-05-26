use anyhow::Result;
use std::path::Path;
use std::process::Stdio;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CLIProvider {
    Antigravity(String),
    Gemini(String),
}

impl CLIProvider {
    pub fn discover() -> Self {
        if let Ok(force) = std::env::var("FORGE_FORCE_CLI") {
            match force.to_lowercase().as_str() {
                "agy" | "antigravity" => {
                    let bin =
                        std::env::var("FORGE_AGY_BINARY").unwrap_or_else(|_| "agy".to_string());
                    return CLIProvider::Antigravity(bin);
                }
                "gemini" => {
                    let bin = std::env::var("FORGE_GEMINI_BINARY")
                        .unwrap_or_else(|_| "gemini".to_string());
                    return CLIProvider::Gemini(bin);
                }
                _ => {}
            }
        }

        if let Ok(bin) = std::env::var("FORGE_AGY_BINARY")
            && !bin.is_empty()
        {
            return CLIProvider::Antigravity(bin);
        }

        if is_in_path("agy") {
            return CLIProvider::Antigravity("agy".to_string());
        }

        if let Ok(bin) = std::env::var("FORGE_GEMINI_BINARY")
            && !bin.is_empty()
        {
            return CLIProvider::Gemini(bin);
        }

        CLIProvider::Gemini("gemini".to_string())
    }

    pub fn bin_path(&self) -> &str {
        match self {
            CLIProvider::Antigravity(path) => path,
            CLIProvider::Gemini(path) => path,
        }
    }

    pub fn format_file_ref(&self, path: &str) -> String {
        match self {
            CLIProvider::Antigravity(_) => path.to_string(),
            CLIProvider::Gemini(_) => format!("@{}", path),
        }
    }
}

pub(crate) fn is_in_path(cmd: &str) -> bool {
    if let Ok(paths) = std::env::var("PATH") {
        for path in std::env::split_paths(&paths) {
            let exe_path = path.join(cmd);
            if exe_path.is_file() {
                return true;
            }
            #[cfg(windows)]
            {
                let exe_path_exe = exe_path.with_extension("exe");
                let exe_path_cmd = exe_path.with_extension("cmd");
                let exe_path_bat = exe_path.with_extension("bat");
                if exe_path_exe.is_file() || exe_path_cmd.is_file() || exe_path_bat.is_file() {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Debug, Clone)]
pub struct SpawnConfig<'a> {
    pub project_root: &'a Path,
    pub workspace_path: &'a Path,
    pub task_id: Option<&'a str>,
    pub global_id: Option<&'a str>,
    pub specification_id: Option<&'a str>,
    pub blueprint_id: Option<&'a str>,
    pub persona_name: &'a str,
    pub is_interactive: bool,
    pub extra_instruction: Option<&'a str>,
    pub timeout_minutes: Option<u64>,
    pub task_path: Option<&'a Path>,
    pub blueprint_path: Option<&'a Path>,
    pub specification_path: Option<&'a Path>,
    pub vision_path: Option<&'a Path>,
    pub facility_context_path: Option<&'a Path>,
    pub manifest_path: Option<&'a Path>,
}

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

impl<'a> SpawnConfig<'a> {
    pub fn build_prompt(&self, provider: &CLIProvider) -> String {
        // Use relative path for @ referencing as gemini CLI handles it better
        let rel_agent_md = format!("forge/assets/agents/{}.md", self.persona_name);
        let agent_ref = provider.format_file_ref(&rel_agent_md);
        let protocol_ref = provider.format_file_ref("forge/protocol.md");

        // Generate ephemeral context content for the prompt
        let mut context_content = String::new();

        if self.task_id.is_some()
            || self.blueprint_id.is_some()
            || self.specification_id.is_some()
            || self.global_id.is_some()
        {
            context_content.push_str("# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\n");
            if let Some(id) = self.task_id {
                context_content.push_str(&format!("task_id: {}\n", id));
            }
            if let Some(id) = self.blueprint_id {
                context_content.push_str(&format!("blueprint_id: {}\n", id));
            }
            if let Some(id) = self.specification_id {
                context_content.push_str(&format!("specification_id: {}\n", id));
            }
            if let Some(id) = self.global_id {
                context_content.push_str(&format!("global_id: {}\n", id));
            }
        }

        context_content.push_str("\n## Semantic Intent (Reasoning Source)\n");
        context_content.push_str(&format!("{}\n", protocol_ref));

        if let Some(v_path) = self.vision_path
            && let Ok(rel) = v_path.strip_prefix(self.project_root)
        {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref(&rel.to_string_lossy())
            ));
        }
        if let Some(f_path) = self.facility_context_path
            && let Ok(rel) = f_path.strip_prefix(self.project_root)
        {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref(&rel.to_string_lossy())
            ));
        }
        if let Some(m_path) = self.manifest_path
            && let Ok(rel) = m_path.strip_prefix(self.project_root)
        {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref(&rel.to_string_lossy())
            ));
        }
        if let Some(s_path) = self.specification_path
            && let Ok(rel) = s_path.strip_prefix(self.project_root)
        {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref(&rel.to_string_lossy())
            ));
            if s_path.exists()
                && let Ok(spec_content) = std::fs::read_to_string(s_path)
            {
                let snippet =
                    if let Some(req_pos) = spec_content.find("## 2. FUNCTIONAL REQUIREMENTS") {
                        &spec_content[req_pos..]
                    } else {
                        &spec_content
                    };
                let snippet_limit = 3000;
                let snippet_trimmed = if snippet.len() > snippet_limit {
                    format!("{}... [TRUNCATED]", &snippet[..snippet_limit])
                } else {
                    snippet.to_string()
                };
                context_content.push_str("\n## Specification Snippet\n");
                context_content.push_str(&snippet_trimmed);
                context_content.push('\n');
            }
        }
        if let Some(bp_path) = self.blueprint_path
            && let Ok(rel) = bp_path.strip_prefix(self.project_root)
        {
            context_content.push_str(&format!(
                "{}\n",
                provider.format_file_ref(&rel.to_string_lossy())
            ));
        }

        if let Some(t_path) = self.task_path
            && let Ok(rel) = t_path.strip_prefix(self.project_root)
        {
            context_content.push_str(&format!(
                "\n## Technical Definition (Context Only)\n{}\n",
                provider.format_file_ref(&rel.to_string_lossy())
            ));
        }

        context_content.push_str("\n## Execution Mode\n");
        if self.is_interactive {
            context_content.push_str("INTERACTIVE: YES\n- You MUST engage the Director for approval via `ask_user`.\n- You SHALL NOT apply plans autonomously.\n");
        } else {
            context_content.push_str("INTERACTIVE: NO (Autonomous Recovery / Batch Mode)\n- You SHALL NOT use `ask_user`.\n- You MUST apply plans and state transitions autonomously.\n");
        }

        if let Some(extra) = self.extra_instruction {
            format!(
                "{} | ADDITIONAL INSTRUCTION: {} | NOTE: Use Forge Industrial Tools via MCP.\n\n{}",
                agent_ref, extra, context_content
            )
        } else {
            format!(
                "{} | NOTE: Use Forge Industrial Tools via MCP.\n\n{}",
                agent_ref, context_content
            )
        }
    }
}

/// RealExecutor implements AgentExecutor using tokio::process::Command.
///
/// PRAGMATIC EXCLUSION: This implementation is untestable without spawning real processes
/// and is thus excluded from strict coverage enforcement. Its behavior is verified via
/// integration tests in the effectful shell.
pub struct RealExecutor;

impl AgentExecutor for RealExecutor {
    fn args(&self, config: &SpawnConfig<'_>) -> Vec<String> {
        let provider = CLIProvider::discover();
        let prompt = config.build_prompt(&provider);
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
                if config.is_interactive {
                    args.push("--prompt-interactive".to_string());
                    args.push(prompt);
                } else {
                    args.push("--dangerously-skip-permissions".to_string());
                    args.push("--print".to_string());
                    args.push(prompt);
                }
            }
            CLIProvider::Gemini(_) => {
                args.push("--skip-trust".to_string());
                if config.is_interactive {
                    args.push("-i".to_string());
                    args.push(prompt);
                } else {
                    args.push("-p".to_string());
                    args.push(prompt);
                    args.push("-y".to_string());
                }
            }
        }
        args
    }

    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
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
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        }

        let mut child = cmd.spawn()?;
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
        })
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
}

#[cfg(test)]
impl AgentExecutor for MockExecutor {
    fn args(&self, _config: &SpawnConfig<'_>) -> Vec<String> {
        vec!["--mock".to_string()]
    }

    async fn start(&self, _config: SpawnConfig<'_>) -> Result<AgentProcess> {
        self.call_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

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
        })
    }
}
