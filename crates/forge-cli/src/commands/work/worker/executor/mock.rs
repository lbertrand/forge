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
    pub pulse_timeout_seconds: Option<u64>,
    pub silence_timeout_seconds: Option<u64>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

impl From<SpawnConfig<'_>> for OwnedSpawnConfig {
    fn from(config: SpawnConfig<'_>) -> Self {
        Self {
            project_root: config.project_root.to_path_buf(),
            workspace_path: config.workspace_path.to_path_buf(),
            task_id: config.task_id.map(std::string::ToString::to_string),
            global_id: config.global_id.map(std::string::ToString::to_string),
            specification_id: config
                .specification_id
                .map(std::string::ToString::to_string),
            blueprint_id: config.blueprint_id.map(std::string::ToString::to_string),
            persona_name: config.persona_name.to_string(),
            is_interactive: config.is_interactive,
            extra_instruction: config
                .extra_instruction
                .map(std::string::ToString::to_string),
            timeout_minutes: config.timeout_minutes,
            pulse_timeout_seconds: config.pulse_timeout_seconds,
            silence_timeout_seconds: config.silence_timeout_seconds,
            model: config.model.map(std::string::ToString::to_string),
            effort: config.effort.map(std::string::ToString::to_string),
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
    pub auto_write_pulse: bool,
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
            auto_write_pulse: false,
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
            auto_write_pulse: false,
        }
    }

    pub fn with_auto_pulse(mut self, auto: bool) -> Self {
        self.auto_write_pulse = auto;
        self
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
        let mut owned: OwnedSpawnConfig = config.clone().into();
        if owned.model.is_none() {
            let provider = super::CLIProvider::discover_from_root(config.project_root);
            let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
            owned.model = super::resolve_model(&config, provider.bin_path(), &quota_provider);
        }
        self.spawned_configs
            .lock()
            .unwrap()
            .push(owned);

        if let Some(ref msg) = self.error_message {
            return Err(anyhow::anyhow!(msg.clone()));
        }

        if self.auto_write_pulse
            && self.should_succeed
            && let Some(ref gid) = config.global_id
        {
            let runtime_dir = config.project_root.join("forge/_runtime/tasks").join(gid);
            let parts: Vec<&str> = gid.split('-').collect();
            let task_file_exists = if parts.len() == 3 {
                let spec_id = parts[0];
                let bp_id = parts[1];
                let task_id = parts[2];
                config
                    .project_root
                    .join("forge/registry/specifications")
                    .join(spec_id)
                    .join("blueprints")
                    .join(bp_id)
                    .join("tasks")
                    .join(format!("{task_id}.md"))
                    .exists()
            } else {
                true
            };

            if task_file_exists {
                let _ = std::fs::create_dir_all(&runtime_dir);
                let pulse_file = runtime_dir.join("pulse.json");

                let (status, phase) = match config.persona_name.to_lowercase().as_str() {
                    "integrator" => ("COMPLETED", "IDLE"),
                    "chief" => ("PROPOSED", "PROPOSED"),
                    "smith" => ("IN_PROGRESS", "INSPECTION"),
                    "inspector" => ("IN_PROGRESS", "AUDIT"),
                    "auditor" => ("IN_PROGRESS", "REVIEW"),
                    "foreman" => ("IN_PROGRESS", "IMPLEMENTATION"),
                    "planner" => ("READY", "IDLE"),
                    _ => ("COMPLETED", "IDLE"),
                };

                let pulse_json = format!(
                    "{{\"schema_version\":1,\"context\":{{\"status\":\"{status}\",\"phase\":\"{phase}\",\"failure_count\":0,\"rework_count\":0}}}}"
                );
                let _ = std::fs::write(&pulse_file, pulse_json);
            }
        }

        let default_stdout = "activity\npulse COMPLETED\n".to_string();
        let stdout_str = self.stdout_content.as_ref().unwrap_or(&default_stdout);
        let stdout = Some(Box::new(tokio::io::BufReader::new(std::io::Cursor::new(
            stdout_str.clone().into_bytes(),
        )))
            as Box<dyn tokio::io::AsyncBufRead + Unpin + Send>);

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
