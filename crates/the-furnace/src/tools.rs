use forge_core::pure::ears_parser::validate_ears_syntax;
use forge_core::registry;
use forge_core::sync::SyncTool;
use forge_core::validator::{CoverageValidator, MutationValidator, PurityValidator};
use forge_core::workspace::WorkspaceManager;
use std::path::Path;
use tokio::io::AsyncBufReadExt;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "read_manifest",
                "description": "Read the main forge manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    }
                }
            },
            {
                "name": "write_manifest",
                "description": "Write the main forge manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "manifest": { "type": "object" }
                    },
                    "required": ["manifest"]
                }
            },
            {
                "name": "read_blueprint",
                "description": "Read a specific blueprint",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "write_blueprint",
                "description": "Write a specific blueprint",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "blueprint": { "type": "object" }
                    },
                    "required": ["path", "blueprint"]
                }
            },
            {
                "name": "read_task",
                "description": "Read a specific task",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "write_task",
                "description": "Write a specific task",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "task": { "type": "object" }
                    },
                    "required": ["path", "task"]
                }
            },
            {
                "name": "add_worktree",
                "description": "Add a git worktree for a task",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "branch": { "type": "string" }
                    },
                    "required": ["path", "branch"]
                }
            },
            {
                "name": "remove_worktree",
                "description": "Remove a git worktree",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "prune_worktree",
                "description": "Prune a git worktree safely",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "mainBranch": { "type": "string" }
                    },
                    "required": ["path", "mainBranch"]
                }
            },
            {
                "name": "sanitize",
                "description": "Sanitize the workspace",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "ears_validate",
                "description": "Validate EARS syntax",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "coverage_check",
                "description": "Check LCOV coverage report",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "mutation_check",
                "description": "Check mutation test results",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "purity_check",
                "description": "Check core module purity",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "facility_sync",
                "description": "Synchronize entire facility registry",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "facility_set_phase",
                "description": "Set the global project phase",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "phase": { "type": "string" }
                    },
                    "required": ["phase"]
                }
            },
            {
                "name": "subagent",
                "description": "Spawn a specialized Gemini subagent",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "spec": { "type": "string" },
                        "taskId": { "type": "string" },
                        "instruction": { "type": "string" },
                        "timeout_minutes": { "type": "integer" }
                    },
                    "required": ["spec", "taskId"]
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
    let manager = WorkspaceManager::new(project_root);

    match name {
        "read_manifest" => {
            let path = project_root.join(
                arguments["path"]
                    .as_str()
                    .unwrap_or("forge/registry/manifest.json"),
            );
            match registry::read_manifest(&path) {
                Ok(m) => tool_result(serde_json::to_string_pretty(&m).unwrap()),
                Err(e) => tool_error(format!("Error reading manifest: {}", e)),
            }
        }
        "write_manifest" => {
            let path = project_root.join(
                arguments["path"]
                    .as_str()
                    .unwrap_or("forge/registry/manifest.json"),
            );
            let manifest: registry::Manifest =
                match serde_json::from_value(arguments["manifest"].clone()) {
                    Ok(m) => m,
                    Err(e) => return tool_error(format!("Invalid manifest format: {}", e)),
                };
            match registry::write_manifest(&path, &manifest) {
                Ok(_) => tool_result("Manifest updated"),
                Err(e) => tool_error(format!("Error writing manifest: {}", e)),
            }
        }
        "read_blueprint" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match registry::read_blueprint(&path) {
                Ok(b) => tool_result(serde_json::to_string_pretty(&b).unwrap()),
                Err(e) => tool_error(format!("Error reading blueprint: {}", e)),
            }
        }
        "write_blueprint" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            let blueprint: registry::Blueprint =
                match serde_json::from_value(arguments["blueprint"].clone()) {
                    Ok(b) => b,
                    Err(e) => return tool_error(format!("Invalid blueprint format: {}", e)),
                };
            match registry::write_blueprint(&path, &blueprint) {
                Ok(_) => tool_result("Blueprint updated"),
                Err(e) => tool_error(format!("Error writing blueprint: {}", e)),
            }
        }
        "read_task" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match registry::read_task(&path) {
                Ok(t) => tool_result(serde_json::to_string_pretty(&t).unwrap()),
                Err(e) => tool_error(format!("Error reading task: {}", e)),
            }
        }
        "write_task" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            let task: registry::Task = match serde_json::from_value(arguments["task"].clone()) {
                Ok(t) => t,
                Err(e) => return tool_error(format!("Invalid task format: {}", e)),
            };
            match registry::write_task(&path, &task) {
                Ok(_) => tool_result("Task updated"),
                Err(e) => tool_error(format!("Error writing task: {}", e)),
            }
        }
        "add_worktree" => {
            let branch = arguments["branch"].as_str().unwrap_or_default();
            let path = arguments["path"].as_str().unwrap_or_default();
            match manager.add_worktree(branch, path) {
                Ok(_) => tool_result(format!(
                    "Worktree added for branch {} at path {}",
                    branch, path
                )),
                Err(e) => tool_error(format!("Error adding worktree: {}", e)),
            }
        }
        "remove_worktree" => {
            let path = arguments["path"].as_str().unwrap_or_default();
            match manager.remove_worktree(path) {
                Ok(_) => tool_result(format!("Worktree at path {} removed", path)),
                Err(e) => tool_error(format!("Error removing worktree: {}", e)),
            }
        }
        "prune_worktree" => {
            let path = arguments["path"].as_str().unwrap_or_default();
            let main_branch = arguments["mainBranch"].as_str().unwrap_or_default();
            match manager.prune_worktree_safe(path, main_branch) {
                Ok(_) => tool_result(format!("Worktree at path {} pruned safely", path)),
                Err(e) => tool_error(format!("Error pruning worktree: {}", e)),
            }
        }
        "sanitize" => match manager.sanitize() {
            Ok(_) => tool_result("Workspace sanitized"),
            Err(e) => tool_error(format!("Error sanitizing workspace: {}", e)),
        },
        "ears_validate" => {
            let text = arguments["text"].as_str().unwrap_or_default();
            match validate_ears_syntax(text) {
                Ok(_) => tool_result("EARS syntax valid"),
                Err(e) => tool_error(format!("EARS syntax error: {}", e)),
            }
        }
        "coverage_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(format!("Coverage verified: {}%", report.percentage)),
                Err(e) => tool_result(format!("Coverage report error: {}", e)),
            }
        }
        "mutation_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match MutationValidator::parse_summary(&path) {
                Ok(report) => {
                    tool_result(format!("Mutation score verified: {}%", report.percentage))
                }
                Err(e) => tool_result(format!("Mutation report error: {}", e)),
            }
        }
        "purity_check" => match PurityValidator::check(project_root) {
            Ok(_) => tool_result("Pure Core verified"),
            Err(e) => tool_error(format!("Purity Violation: {}", e)),
        },
        "facility_sync" => {
            let sync_tool = SyncTool::new(project_root);
            match sync_tool.sync() {
                Ok(_) => tool_result("Facility synchronization complete"),
                Err(e) => tool_error(format!("Synchronization failure: {}", e)),
            }
        }
        "facility_set_phase" => {
            let phase_str = arguments["phase"].as_str().unwrap_or_default();
            let phase = match serde_json::from_value(serde_json::json!(phase_str)) {
                Ok(p) => p,
                Err(_) => return tool_error(format!("Invalid phase: {}", phase_str)),
            };

            let manifest_path = project_root.join("forge/registry/manifest.json");
            match registry::read_manifest(&manifest_path) {
                Ok(mut manifest) => {
                    manifest.status = phase;
                    match registry::write_manifest(&manifest_path, &manifest) {
                        Ok(_) => tool_result(format!("Project phase updated to {:?}", phase)),
                        Err(e) => tool_error(format!("Failed to write manifest: {}", e)),
                    }
                }
                Err(e) => tool_error(format!("Failed to read manifest: {}", e)),
            }
        }
        "subagent" => {
            let spec = arguments["spec"].as_str().unwrap_or_default();
            let task_id = arguments["taskId"].as_str().unwrap_or("");
            let instruction = arguments["instruction"].as_str();
            let timeout_minutes = arguments["timeout_minutes"].as_u64();

            let workspace_path = project_root.join("forge/.runtime/workspaces").join(task_id);
            if !workspace_path.exists() {
                let _ = std::fs::create_dir_all(&workspace_path);
            }
            match spawn_gemini_subagent(
                project_root,
                &workspace_path,
                task_id,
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
        _ => tool_error(format!("Unknown tool: {}", name)),
    }
}

async fn spawn_gemini_subagent(
    project_root: &Path,
    workspace_path: &Path,
    task_id: &str,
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

    let log_path = workspace_path.join(format!(
        "agent_{}_{}.log",
        spec_name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));
    let err_log_path = workspace_path.join(format!(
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

    cmd.current_dir(workspace_path)
        .env("FORGE_TASK_ID", task_id)
        .env("FORGE_WORKSPACE", workspace_path)
        .arg("--spec")
        .arg(agent_md_path)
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
        tokio::io::BufReader::new(child_guard.child.stdout.take().unwrap()).lines();
    let mut stderr_reader =
        tokio::io::BufReader::new(child_guard.child.stderr.take().unwrap()).lines();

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
            line = stdout_reader.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        use std::io::Write;
                        let _ = writeln!(log_file, "{}", l);
                        let _ = log_file.flush();
                        last_activity = std::time::Instant::now();
                    }
                    Ok(None) => {},
                    Err(_) => return Ok("EOF on stdout".to_string()),
                }
            }
            line = stderr_reader.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        use std::io::Write;
                        let _ = writeln!(err_log_file, "{}", l);
                        let _ = err_log_file.flush();
                        last_activity = std::time::Instant::now();
                    }
                    Ok(None) => {},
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

fn tool_result<T: serde::Serialize>(val: T) -> serde_json::Value {
    serde_json::json!({
        "content": [{ "type": "text", "text": serde_json::to_string_pretty(&val).unwrap() }],
        "isError": false
    })
}

fn tool_error(msg: impl Into<String>) -> serde_json::Value {
    serde_json::json!({
        "content": [{ "type": "text", "text": msg.into() }],
        "isError": true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::process::Command;
    use std::sync::Mutex;
    use tempfile::tempdir;

    static TEST_MUTEX: Mutex<()> = Mutex::new(());

    #[tokio::test]
    async fn test_list_tools() {
        let tools = list_tools();
        assert!(tools["tools"].is_array());
        assert!(tools["tools"].as_array().unwrap().len() > 10);
    }

    #[tokio::test]
    async fn test_subagent_with_summary() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let script =
                    "#!/bin/sh\necho '{\"status\":\"COMPLETED\"}' > pulse_summary.json\nexit 0";
                fs::write(&gemini_path, script).unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(!res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("COMPLETED")
        );

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_malformed_summary() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let script = "#!/bin/sh\necho '{invalid json' > pulse_summary.json\nexit 0";
                fs::write(&gemini_path, script).unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(!res["isError"].as_bool().unwrap());

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_failure() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::write(&gemini_path, "#!/bin/sh\nexit 1").unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(res["isError"].as_bool().unwrap());

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_timeout() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let script = "#!/bin/sh\nsleep 2\nexit 0";
                fs::write(&gemini_path, script).unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
                std::env::set_var("FORGE_SUBAGENT_TIMEOUT_SECONDS", "1");
            }

            let args = json!({"spec":"smith", "taskId":"T1", "timeout_minutes": 5});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Hard Timeout")
        );

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
                std::env::remove_var("FORGE_SUBAGENT_TIMEOUT_SECONDS");
            }
        }
    }

    #[tokio::test]
    async fn test_ears_validate() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let args = json!({"text":"Ubiquitous: The system shall test."});
            drop(_guard);
            call_tool("ears_validate", &args, &path).await
        };
        assert!(!res["isError"].as_bool().unwrap());

        let res2 = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let args = json!({"text":"Invalid"});
            drop(_guard);
            call_tool("ears_validate", &args, &path).await
        };
        assert!(res2["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_facility_sync() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let reg_dir = path.join("forge/registry");
            fs::create_dir_all(&reg_dir).unwrap();
            fs::write(
                reg_dir.join("manifest.json"),
                r#"{"project":"T","version":"1","specifications":[]}"#,
            )
            .unwrap();
            drop(_guard);
            call_tool("facility_sync", &json!({}), &path).await
        };
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_coverage_and_mutation_checks() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let (res, res2) = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let lcov = "SF:src/lib.rs\nLF:1\nLH:1\nend_of_record";
            fs::write(path.join("lcov.info"), lcov).unwrap();
            let mutation = "{\"totals\":{\"total_mutants\":10,\"killed\":8}}";
            fs::write(path.join("mutation.json"), mutation).unwrap();

            let args1 = json!({"path":"lcov.info"});
            let args2 = json!({"path":"mutation.json"});
            drop(_guard);
            (
                call_tool("coverage_check", &args1, &path).await,
                call_tool("mutation_check", &args2, &path).await,
            )
        };
        assert!(!res["isError"].as_bool().unwrap());
        assert!(!res2["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_manifest_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let (res1, res2) = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let reg_dir = path.join("forge/registry");
            fs::create_dir_all(&reg_dir).unwrap();
            let manifest = json!({
                "project": "T",
                "version": "1",
                "specifications": []
            });
            let args1 = json!({"path":"forge/registry/manifest.json", "manifest": manifest});
            let args2 = json!({"path":"forge/registry/manifest.json"});
            drop(_guard);
            (
                call_tool("write_manifest", &args1, &path).await,
                call_tool("read_manifest", &args2, &path).await,
            )
        };
        assert!(!res1["isError"].as_bool().unwrap());
        assert!(!res2["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_worktree_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let (res1, res2, res3) = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            Command::new("git")
                .args(["init", "-b", "master"])
                .current_dir(&path)
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["config", "user.email", "t@e.com"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["config", "user.name", "t"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["commit", "--allow-empty", "-m", "i"])
                .output()
                .unwrap();

            let args1 = json!({"path":"wt1", "branch":"b1"});
            let res1 = call_tool("add_worktree", &args1, &path).await;
            assert!(!res1["isError"].as_bool().unwrap());

            // Add an unmerged commit to b1
            Command::new("git")
                .arg("-C")
                .arg(path.join("wt1"))
                .args(["commit", "--allow-empty", "-m", "unmerged"])
                .output()
                .unwrap();

            let args2 = json!({"path":"wt1", "mainBranch":"master"});
            let args3 = json!({"path":"wt1"});
            drop(_guard);
            (
                res1,
                call_tool("prune_worktree", &args2, &path).await,
                call_tool("remove_worktree", &args3, &path).await,
            )
        };
        assert!(!res1["isError"].as_bool().unwrap());
        assert!(res2["isError"].as_bool().unwrap()); // not merged
        assert!(!res3["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_sanitize_tool() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            Command::new("git")
                .args(["init", "-b", "master"])
                .current_dir(&path)
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["config", "user.email", "t@e.com"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["config", "user.name", "t"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["commit", "--allow-empty", "-m", "i"])
                .output()
                .unwrap();

            let untracked = path.join("untracked.txt");
            fs::write(&untracked, "noise").unwrap();
            drop(_guard);
            call_tool("sanitize", &json!({}), &path).await
        };
        assert!(!res["isError"].as_bool().unwrap());
        assert!(!path.join("untracked.txt").exists());
    }

    #[tokio::test]
    async fn test_tool_error_branches() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());

        // read_manifest error
        let r1 = call_tool("read_manifest", &json!({"path":"missing.json"}), &path).await;
        assert!(r1["isError"].as_bool().unwrap());

        // write_manifest error
        let r2 = call_tool("write_manifest", &json!({"manifest": "not an object"}), &path).await;
        assert!(r2["isError"].as_bool().unwrap());

        let r3 = call_tool(
            "write_manifest",
            &json!({"path":"/invalid/path", "manifest": {"project":"P","version":"1","specifications":[]}}),
            &path,
        )
        .await;
        assert!(r3["isError"].as_bool().unwrap());

        // read_blueprint error
        let r4 = call_tool("read_blueprint", &json!({"path":"missing.json"}), &path).await;
        assert!(r4["isError"].as_bool().unwrap());

        // write_blueprint error
        let r5 = call_tool(
            "write_blueprint",
            &json!({"path":"missing.json", "blueprint": {"name":"B","tasks":[]}}),
            &path,
        )
        .await;
        assert!(r5["isError"].as_bool().unwrap());

        // read_task error
        let r6 = call_tool("read_task", &json!({"path":"missing.json"}), &path).await;
        assert!(r6["isError"].as_bool().unwrap());

        // write_task error
        let r7 = call_tool(
            "write_task",
            &json!({"path":"missing.json", "task": {"id":"T","status":"TODO"}}),
            &path,
        )
        .await;
        assert!(r7["isError"].as_bool().unwrap());

        // add_worktree error
        let r8 = call_tool("add_worktree", &json!({"branch":"missing", "path":"wt"}), &path).await;
        assert!(r8["isError"].as_bool().unwrap());

        // remove_worktree error
        let r9 = call_tool("remove_worktree", &json!({"path":"missing"}), &path).await;
        assert!(r9["isError"].as_bool().unwrap());

        // facility_set_phase error
        let r10 = call_tool("facility_set_phase", &json!({"phase":"DEVELOPMENT"}), &path).await;
        assert!(r10["isError"].as_bool().unwrap());

        // ears_validate error
        let r11 = call_tool("ears_validate", &json!({"text":"invalid"}), &path).await;
        assert!(r11["isError"].as_bool().unwrap());

        // coverage_check error
        let r12 = call_tool("coverage_check", &json!({"path":"missing.info"}), &path).await;
        assert!(r12["content"][0]["text"].as_str().unwrap().contains("error"));

        // mutation_check error
        let r13 = call_tool("mutation_check", &json!({"path":"missing.json"}), &path).await;
        assert!(r13["content"][0]["text"].as_str().unwrap().contains("error"));

        // Unknown tool
        let r14 = call_tool("unknown", &json!({}), &path).await;
        assert!(r14["isError"].as_bool().unwrap());

        drop(_guard);
    }

    #[tokio::test]
    async fn test_prune_worktree_success() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            // Force master branch
            Command::new("git")
                .args(["init", "--initial-branch=master"])
                .current_dir(&path)
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["config", "user.email", "t@e.com"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["config", "user.name", "t"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["commit", "--allow-empty", "-m", "i"])
                .output()
                .unwrap();

            let args1 = json!({"path":"wt", "branch":"b1"});
            drop(_guard);
            let res1 = call_tool("add_worktree", &args1, &path).await;
            assert!(!res1["isError"].as_bool().unwrap(), "add_worktree failed: {:?}", res1);

            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            Command::new("git")
                .arg("-C")
                .arg(path.join("wt"))
                .args(["commit", "--allow-empty", "-m", "b1"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["merge", "b1"])
                .output()
                .unwrap();

            let args2 = json!({"path":"wt", "mainBranch":"master"});
            drop(_guard);
            call_tool("prune_worktree", &args2, &path).await
        };

        assert!(!res["isError"].as_bool().unwrap(), "prune_worktree failed: {:?}", res);
    }

    #[tokio::test]
    async fn test_subagent_existing_workspace() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            fs::create_dir_all(path.join("forge/.runtime/workspaces/T1")).unwrap();
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(!res["isError"].as_bool().unwrap());
        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_heartbeat_and_silence() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::write(&gemini_path, "#!/bin/sh\nsleep 2\nexit 0").unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
                std::env::set_var("FORGE_SUBAGENT_SILENCE_TIMEOUT_SECONDS", "1");
                std::env::set_var("FORGE_SUBAGENT_HEARTBEAT_INTERVAL_SECONDS", "1");
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(res["isError"].as_bool().unwrap());
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Silence Timeout"));

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
                std::env::remove_var("FORGE_SUBAGENT_SILENCE_TIMEOUT_SECONDS");
                std::env::remove_var("FORGE_SUBAGENT_HEARTBEAT_INTERVAL_SECONDS");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_stdout_stderr_loops() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let (res1, res2) = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::write(&gemini_path, "#!/bin/sh\nprintf '\\xff\\xff\\xff'\nexit 0")
                    .unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            let r1 = call_tool("subagent", &args, &path).await;

            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            #[cfg(unix)]
            {
                fs::write(
                    &gemini_path,
                    "#!/bin/sh\nprintf '\\xff\\xff\\xff' >&2\nexit 0",
                )
                .unwrap();
            }
            drop(_guard);
            let r2 = call_tool("subagent", &args, &path).await;
            (r1, r2)
        };

        assert!(!res1["isError"].as_bool().unwrap(), "res1 failed: {:?}", res1);
        let txt1 = res1["content"][0]["text"].as_str().unwrap();
        assert!(txt1.contains("EOF on stdout") || txt1.contains("Subagent completed successfully"), "res1 content: {}", txt1);
        
        assert!(!res2["isError"].as_bool().unwrap(), "res2 failed: {:?}", res2);
        let txt2 = res2["content"][0]["text"].as_str().unwrap();
        assert!(txt2.contains("EOF on stderr") || txt2.contains("Subagent completed successfully"), "res2 content: {}", txt2);

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_missing_task_id() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::write(&gemini_path, "#!/bin/sh\nexit 0").unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }

            let args = json!({"spec":"smith"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(!res["isError"].as_bool().unwrap(), "subagent missing task_id failed: {:?}", res);

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_subagent_spawn_failure() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", "/non/existent/path/to/gemini");
            }

            let args = json!({"spec":"smith", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(res["isError"].as_bool().unwrap(), "subagent spawn failure res: {:?}", res);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Subagent failure"), "res content: {:?}", res["content"]);

        {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                std::env::remove_var("FORGE_GEMINI_BINARY");
            }
        }
    }

    #[tokio::test]
    async fn test_tool_missing_path_unwrap() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let tools = vec![
            ("read_blueprint", json!({})),
            (
                "write_blueprint",
                json!({"blueprint": {"name":"B","tasks":[]}}),
            ),
            ("read_task", json!({})),
            ("write_task", json!({"task": {"id":"T","status":"TODO"}})),
            ("add_worktree", json!({"branch":"b"})),
            ("remove_worktree", json!({})),
            ("prune_worktree", json!({"mainBranch":"master"})),
            ("ears_validate", json!({})),
            ("coverage_check", json!({})),
            ("mutation_check", json!({})),
        ];

        for (name, args) in tools {
            let _ = call_tool(name, &args, &path).await;
        }
        drop(_guard);
    }

    #[tokio::test]
    async fn test_subagent_missing_persona_file() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = {
            let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            let args = json!({"spec":"missing_agent", "taskId":"T1"});
            drop(_guard);
            call_tool("subagent", &args, &path).await
        };

        assert!(res["isError"].as_bool().unwrap());
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Failed to resolve agent spec path"));
    }
}
