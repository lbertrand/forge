use crate::commands::work::utils::timestamp;
use anyhow::Result;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

#[derive(Debug, Clone)]
pub struct SpawnConfig<'a> {
    pub project_root: &'a Path,
    pub workspace_path: &'a Path,
    pub task_id: &'a str,
    pub global_id: &'a str,
    pub specification_id: &'a str,
    pub blueprint_id: &'a str,
    pub persona_name: &'a str,
    pub extra_instruction: Option<&'a str>,
    pub timeout_minutes: Option<u64>,
    pub task_path: Option<&'a Path>,
    pub blueprint_path: Option<&'a Path>,
    pub specification_path: Option<&'a Path>,
    pub vision_path: Option<&'a Path>,
}

#[allow(async_fn_in_trait)]
pub trait AgentExecutor: Send + Sync {
    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess>;
}

pub struct AgentProcess {
    pub stdout: Option<Box<dyn tokio::io::AsyncBufRead + Unpin + Send>>,
    pub stderr: Option<Box<dyn tokio::io::AsyncBufRead + Unpin + Send>>,
    pub exit_status: tokio::sync::oneshot::Receiver<Result<std::process::ExitStatus>>,
}

/// RealExecutor implements AgentExecutor using tokio::process::Command.
///
/// PRAGMATIC EXCLUSION: This implementation is untestable without spawning real processes
/// and is thus excluded from strict coverage enforcement. Its behavior is verified via
/// integration tests in the effectful shell.
pub struct RealExecutor;

impl AgentExecutor for RealExecutor {
    async fn start(&self, config: SpawnConfig<'_>) -> Result<AgentProcess> {
        let gemini_bin =
            std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());

        // Use relative path for @ referencing as gemini CLI handles it better
        let rel_agent_md = format!("forge/assets/agents/{}.md", config.persona_name);

        // Generate ephemeral context content for the prompt
        let mut context_content = format!(
            "# FORGE OPERATIONAL CONTEXT\n\n## Identifiers\ntask_id: {}\nblueprint_id: {}\nspecification_id: {}\nglobal_id: {}\n",
            config.task_id, config.blueprint_id, config.specification_id, config.global_id
        );

        context_content.push_str("\n## Semantic Intent (Reasoning Source)\n");
        if let Some(v_path) = config.vision_path
            && let Ok(rel) = v_path.strip_prefix(config.project_root)
        {
            context_content.push_str(&format!("@{}\n", rel.display()));
        }
        if let Some(s_path) = config.specification_path
            && let Ok(rel) = s_path.strip_prefix(config.project_root)
        {
            context_content.push_str(&format!("@{}\n", rel.display()));
        }
        if let Some(bp_path) = config.blueprint_path
            && let Ok(rel) = bp_path.strip_prefix(config.project_root)
        {
            context_content.push_str(&format!("@{}\n", rel.display()));
        }

        if let Some(t_path) = config.task_path
            && let Ok(rel) = t_path.strip_prefix(config.project_root)
        {
            context_content.push_str(&format!(
                "\n## Technical Definition (Context Only)\n@{}\n",
                rel.display()
            ));
        }

        let prompt = if let Some(extra) = config.extra_instruction {
            format!(
                "@{} | ADDITIONAL INSTRUCTION: {} | NOTE: Use Forge Industrial Tools via MCP.\n\n{}",
                rel_agent_md, extra, context_content
            )
        } else {
            format!(
                "@{} | NOTE: Use Forge Industrial Tools via MCP.\n\n{}",
                rel_agent_md, context_content
            )
        };

        let mut cmd = tokio::process::Command::new(&gemini_bin);
        cmd.kill_on_drop(true)
            .current_dir(config.workspace_path)
            .env("FORGE_AGENT_ROLE", config.persona_name.to_uppercase())
            .env("FORGE_TASK_SCOPE", config.global_id)
            .env("FORGE_GLOBAL_ID", config.global_id)
            .env("FORGE_ROOT", config.project_root);

        // Parse FORGE_MODEL if set
        let forge_model = std::env::var("FORGE_MODEL").ok();

        if let Some(model) = forge_model {
            cmd.arg("-m").arg(model);
        }

        cmd.arg("-p")
            .arg(&prompt)
            .arg("-y")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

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

pub fn process_log_line(
    line: &str,
    log_file: &mut std::fs::File,
    agent_tag: &str,
    global_id: &str,
    suppressing_error: &mut bool,
) {
    let _ = writeln!(log_file, "{}", line);
    let _ = log_file.flush();
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    if trimmed.contains("Retrying with backoff...") && trimmed.contains("GaxiosError:") {
        *suppressing_error = true;
        let summary = line.split("GaxiosError:").next().unwrap_or(line).trim();
        println!(
            "[{}] [{}] [{}] {}",
            timestamp(),
            agent_tag,
            global_id,
            summary
        );
        return;
    }

    if *suppressing_error {
        let is_error_dump = line.starts_with(' ')
            || trimmed.starts_with('}')
            || trimmed.starts_with(']')
            || trimmed.starts_with('{')
            || trimmed.starts_with('[')
            || trimmed.starts_with('"')
            || trimmed.starts_with('\'')
            || trimmed.starts_with("config:")
            || trimmed.starts_with("response:")
            || trimmed.starts_with("error:")
            || trimmed.starts_with("status:")
            || trimmed.starts_with("statusText:")
            || trimmed.starts_with("request:")
            || trimmed.starts_with("headers:")
            || trimmed.starts_with("data:")
            || trimmed.starts_with("Symbol(")
            || trimmed.starts_with("retry:");

        if is_error_dump {
            return;
        } else {
            *suppressing_error = false;
        }
    }

    let lower = trimmed.to_lowercase();
    if lower.contains("yolo mode")
        || lower.contains("cached credentials")
        || lower.contains("automatically approved")
    {
        return;
    }
    if lower.contains("jsonrpc") || lower.contains("executing tool") || trimmed.starts_with("●") {
        return;
    }
    if trimmed.contains("pulse FINISHED")
        || trimmed.contains("pulse COMPLETED")
        || trimmed.contains("pulse FAILED")
    {
        return;
    }
    if trimmed.ends_with("()") && !trimmed.contains(' ') {
        return;
    }
    println!(
        "[{}] [{}] [{}] {}",
        timestamp(),
        agent_tag,
        global_id,
        trimmed
    );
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
}

#[cfg(test)]
impl AgentExecutor for MockExecutor {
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
