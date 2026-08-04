use anyhow::Result;

use super::{AgentExecutor, AgentProcess, SpawnConfig};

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
    pub model: Option<String>,
    pub effort: Option<String>,
}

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
            model: config.model.map(|s| s.to_string()),
            effort: config.effort.map(|s| s.to_string()),
        }
    }
}

pub struct MockExecutor {
    pub should_succeed: bool,
    pub error_message: Option<String>,
    pub call_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub delay: Option<std::time::Duration>,
    pub stdout_content: Option<String>,
    pub stderr_content: Option<String>,
    pub spawned_configs: std::sync::Arc<std::sync::Mutex<Vec<OwnedSpawnConfig>>>,
}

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
