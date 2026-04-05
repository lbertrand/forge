use crate::tools::{tool_error, tool_result};
use std::path::Path;
use tokio::io::AsyncBufReadExt;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "subagent",
                "description": "Spawn a specialized Gemini subagent",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "spec": { "type": "string" },
                        "global_id": { "type": "string" },
                        "instruction": { "type": "string" },
                        "timeout_minutes": { "type": "integer" }
                    },
                    "required": ["spec", "global_id"]
                }
            }
        ]
    })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
) -> serde_json::Value {
    match name {
        "subagent" => {
            let spec = arguments["spec"].as_str().unwrap_or_default();
            let global_id = arguments["global_id"].as_str().unwrap_or("");
            let instruction = arguments["instruction"].as_str();
            let timeout_minutes = arguments["timeout_minutes"].as_u64();

            let workspace_path = project_root
                .join("forge/.runtime/workspaces")
                .join(global_id);
            if !workspace_path.exists() {
                let _ = std::fs::create_dir_all(&workspace_path);
            }
            match spawn_gemini_subagent(
                project_root,
                &workspace_path,
                global_id,
                spec,
                instruction,
                timeout_minutes,
            )
            .await
            {
                Ok(summary) => tool_result(serde_json::json!({ "summary": summary })),
                Err(e) => tool_error(format!("Subagent failure: {}", e)),
            }
        }
        _ => tool_error(format!("Unknown agent tool: {}", name)),
    }
}

async fn spawn_gemini_subagent(
    project_root: &Path,
    workspace_path: &Path,
    _global_id: &str,
    spec_name: &str,
    _instruction: Option<&str>,
    timeout_minutes: Option<u64>,
) -> anyhow::Result<String> {
    let agent_md_path = match std::fs::canonicalize(
        project_root
            .join("forge/assets/agents")
            .join(format!("{}.md", spec_name)),
    ) {
        Ok(p) => p,
        Err(e) => anyhow::bail!("Failed to resolve agent spec path: {}", e),
    };

    let audit_dir = workspace_path.join("forge/.runtime/audit");
    std::fs::create_dir_all(&audit_dir)?;

    let log_path = audit_dir.join(format!(
        "agent_{}_{}.log",
        spec_name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));
    let err_log_path = audit_dir.join(format!(
        "agent_{}_{}_err.log",
        spec_name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));

    let mut log_file = std::fs::File::create(&log_path)
        .map_err(|e| anyhow::anyhow!("Failed to create log file: {}", e))?;
    let mut err_log_file = std::fs::File::create(&err_log_path)
        .map_err(|e| anyhow::anyhow!("Failed to create error log file: {}", e))?;

    let gemini_bin = std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());
    let mut cmd = tokio::process::Command::new(&gemini_bin);

    let prompt = format!(
        "@{} | NOTE: Use Forge Industrial Tools via MCP. Your FORGE OPERATIONAL CONTEXT has been provided via your system prompt.",
        agent_md_path.display()
    );

    cmd.kill_on_drop(true)
        .current_dir(workspace_path)
        .env("FORGE_AGENT_ROLE", spec_name.to_uppercase())
        .arg("-p")
        .arg(prompt)
        .arg("-y")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| anyhow::anyhow!("Spawn failure: {}", e))?;

    struct ChildGuard {
        child: tokio::process::Child,
    }
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.child.start_kill();
        }
    }
    let mut child_guard = ChildGuard { child };

    let mut stdout_reader =
        Some(tokio::io::BufReader::new(child_guard.child.stdout.take().unwrap()).lines());
    let mut stderr_reader =
        Some(tokio::io::BufReader::new(child_guard.child.stderr.take().unwrap()).lines());

    let timeout_secs = std::env::var("FORGE_SUBAGENT_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(timeout_minutes.unwrap_or(60) * 60);
    let silence_secs = std::env::var("FORGE_SUBAGENT_SILENCE_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10 * 60);
    let heartbeat_interval = std::env::var("FORGE_SUBAGENT_HEARTBEAT_INTERVAL_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);

    let start_time = std::time::Instant::now();
    let mut last_activity = std::time::Instant::now();
    let mut last_heartbeat = std::time::Instant::now();

    loop {
        tokio::select! {
            line = async {
                if let Some(ref mut r) = stdout_reader {
                    r.next_line().await
                } else {
                    std::future::pending().await
                }
            } => {
                match line {
                    Ok(Some(l)) => {
                        use std::io::Write;
                        let _ = writeln!(log_file, "{}", l);
                        let _ = log_file.flush();
                        last_activity = std::time::Instant::now();
                    }
                    Ok(None) => stdout_reader = None,
                    Err(_) => return Ok("EOF on stdout".to_string()),
                }
            }
            line = async {
                if let Some(ref mut r) = stderr_reader {
                    r.next_line().await
                } else {
                    std::future::pending().await
                }
            } => {
                match line {
                    Ok(Some(l)) => {
                        use std::io::Write;
                        let _ = writeln!(err_log_file, "{}", l);
                        let _ = err_log_file.flush();
                        last_activity = std::time::Instant::now();
                    }
                    Ok(None) => stderr_reader = None,
                    Err(_) => return Ok("EOF on stderr".to_string()),
                }
            }
            status = child_guard.child.wait() => {
                match status {
                    Ok(s) if s.success() => {
                        let summary_path = workspace_path.join("pulse_summary.json");
                        if summary_path.exists() {
                            return std::fs::read_to_string(summary_path).map_err(Into::into);
                        }
                        return Ok("Subagent completed successfully without summary.".to_string());
                    }
                    Ok(s) => anyhow::bail!("Subagent exited with error status: {}", s),
                    Err(e) => anyhow::bail!("Error waiting for subagent: {}", e),
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {
                if start_time.elapsed().as_secs() > timeout_secs {
                    anyhow::bail!("Hard Timeout reached after {} seconds", timeout_secs);
                }
                if last_activity.elapsed().as_secs() > silence_secs {
                    anyhow::bail!("Silence Timeout: No activity for {} seconds", silence_secs);
                }
                if last_heartbeat.elapsed().as_secs() >= heartbeat_interval {
                    use std::io::Write;
                    let _ = writeln!(err_log_file, "[GOVERNOR] Heartbeat check at {:?}", std::time::Instant::now());
                    let _ = err_log_file.flush();
                    last_heartbeat = std::time::Instant::now();
                }
            }
        }
    }
}
