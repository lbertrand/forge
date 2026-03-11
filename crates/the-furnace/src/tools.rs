use forge_core::registry;
use forge_core::validator::{CoverageValidator, MutationValidator, PurityValidator};
use forge_core::workspace::WorkspaceManager;
use std::path::Path;
use tokio::io::AsyncBufReadExt;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "read_manifest",
                "description": "Read the project manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "write_manifest",
                "description": "Write the project manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "manifest": { "type": "object" }
                    },
                    "required": ["path", "manifest"]
                }
            },
            {
                "name": "read_blueprint",
                "description": "Read a blueprint manifest",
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
                "description": "Write a blueprint manifest",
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
                "description": "Read a task definition",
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
                "description": "Write a task definition",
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
                "description": "Add a new git worktree",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "branch": { "type": "string" },
                        "path": { "type": "string" }
                    },
                    "required": ["branch", "path"]
                }
            },
            {
                "name": "remove_worktree",
                "description": "Forcefully remove a git worktree (Bypasses safety checks)",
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
                "description": "Safely remove a git worktree after verifying merge and cleanliness (RE-29)",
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
                "description": "Clean untracked files from the workspace",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "subagent",
                "description": "Delegate technical work to a sub-agent",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "recipe": {
                            "type": "string",
                            "enum": ["analyst", "planner", "smith", "foreman", "auditor", "inspector", "chief"]
                        },
                        "taskId": { "type": "string" },
                        "recipeVersion": { "type": "string" },
                        "timeout_minutes": { "type": "integer", "description": "Maximum execution time in minutes" },
                        "freshContext": { "type": "boolean", "description": "If true, the sub-agent will receive a clean context window (RE-28)" }
                    },
                    "required": ["recipe", "taskId"]
                }
            },
            {
                "name": "ears_validate",
                "description": "Validate a requirement string against EARS syntax",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "purity_check",
                "description": "Verify that Pure Core modules contain no side-effecting imports or calls (RE-27)",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "facility_set_phase",
                "description": "Set the global project phase in the manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "phase": { "type": "string" }
                    },
                    "required": ["phase"]
                }
            },
            {
                "name": "facility_sync",
                "description": "Synchronize all Specifications and Blueprints across the facility (Updates statuses and renders views)",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "mutation_check",
                "description": "Analyze mutation testing report (RE-30)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "coverage_check",
                "description": "Analyze LCOV coverage report",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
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
        "read_manifest" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match registry::read_manifest(&path) {
                Ok(m) => tool_result(serde_json::to_string_pretty(&m).unwrap()),
                Err(e) => tool_error(format!("Error reading manifest: {}", e)),
            }
        }
        "write_manifest" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Manifest>(arguments["manifest"].clone()) {
                Ok(m) => match registry::write_manifest(&path, &m) {
                    Ok(_) => tool_result("Manifest written successfully"),
                    Err(e) => tool_error(format!("Error writing manifest: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid manifest format: {}", e)),
            }
        }
        "read_blueprint" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match std::fs::read_to_string(&path) {
                Ok(content) => tool_result(content),
                Err(e) => tool_error(format!("Error reading blueprint: {}", e)),
            }
        }
        "write_blueprint" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Blueprint>(arguments["blueprint"].clone()) {
                Ok(b) => match registry::write_blueprint(&path, &b) {
                    Ok(_) => tool_result("Blueprint written successfully"),
                    Err(e) => tool_error(format!("Error writing blueprint: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid blueprint format: {}", e)),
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
            match serde_json::from_value::<registry::Task>(arguments["task"].clone()) {
                Ok(t) => match registry::write_task(&path, &t) {
                    Ok(_) => tool_result("Task written successfully"),
                    Err(e) => tool_error(format!("Error writing task: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid task format: {}", e)),
            }
        }
        "add_worktree" => {
            let branch = arguments["branch"].as_str().unwrap_or_default();
            let path = arguments["path"].as_str().unwrap_or_default();
            let manager = WorkspaceManager::new(project_root);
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
            let manager = WorkspaceManager::new(project_root);
            match manager.remove_worktree(path) {
                Ok(_) => tool_result(format!("Worktree at path {} removed forcefully", path)),
                Err(e) => tool_error(format!("Error removing worktree: {}", e)),
            }
        }
        "prune_worktree" => {
            let path = arguments["path"].as_str().unwrap_or_default();
            let main_branch = arguments["mainBranch"].as_str().unwrap_or_default();
            let manager = WorkspaceManager::new(project_root);
            match manager.prune_worktree_safe(path, main_branch) {
                Ok(_) => tool_result(format!("Worktree at path {} pruned safely", path)),
                Err(e) => tool_error(format!("Safety Check Failed: {}", e)),
            }
        }
        "sanitize" => {
            let manager = WorkspaceManager::new(project_root);
            match manager.sanitize() {
                Ok(_) => tool_result("Workspace sanitized"),
                Err(e) => tool_error(format!("Error sanitizing workspace: {}", e)),
            }
        }
        "ears_validate" => {
            let text = arguments["text"].as_str().unwrap_or_default();
            match forge_core::pure::ears_parser::validate_ears_syntax(text) {
                Ok(_) => tool_result("Valid EARS syntax"),
                Err(e) => tool_error(format!("Invalid EARS syntax: {}", e)),
            }
        }
        "purity_check" => match PurityValidator::check(project_root) {
            Ok(_) => tool_result("Pure Core verified"),
            Err(e) => tool_error(format!("Purity Violation: {}", e)),
        },
        "facility_set_phase" => {
            let phase_str = arguments["phase"].as_str().unwrap_or_default();
            let phase = match serde_json::from_value::<forge_core::pure::task_machine::ProjectPhase>(
                serde_json::json!(phase_str),
            ) {
                Ok(p) => p,
                Err(_) => return tool_error(format!("Invalid phase: {}", phase_str)),
            };

            let manifest_path = project_root.join("forge/registry/manifest.json");
            let transaction = forge_core::transaction::AtomicTransaction::new(&manifest_path);
            match transaction.execute(|manifest: &mut forge_core::registry::Manifest| {
                manifest.status = phase;
                Ok(())
            }) {
                Ok(_) => tool_result(format!("Project phase set to {}", phase)),
                Err(e) => tool_error(format!("Failed to set phase: {}", e)),
            }
        }
        "facility_sync" => {
            let tool = forge_core::sync::SyncTool::new(project_root);
            match tool.sync() {
                Ok(_) => tool_result("Facility synchronization complete"),
                Err(e) => tool_error(format!("Synchronization failed: {}", e)),
            }
        }
        "subagent" => {
            let recipe = arguments["recipe"].as_str().unwrap_or_default();
            let task_id = arguments["taskId"].as_str();
            let timeout_minutes = arguments["timeout_minutes"].as_u64().unwrap_or(60);

            let mut run_dir = project_root.to_path_buf();
            if let Some(id) = task_id {
                let workspace_path = project_root.join("forge/.runtime/workspaces").join(id);
                if workspace_path.exists() {
                    run_dir = workspace_path;
                }
            }

            let gemini_bin =
                std::env::var("FORGE_GEMINI_BINARY").unwrap_or_else(|_| "gemini".to_string());
            let mut cmd = tokio::process::Command::new(gemini_bin);

            let agent_md_path = match std::fs::canonicalize(
                project_root
                    .join("forge/assets/agents")
                    .join(format!("{}.md", recipe)),
            ) {
                Ok(p) => p,
                Err(e) => return tool_error(format!("Failed to resolve agent spec path: {}", e)),
            };

            let id_tag = task_id.unwrap_or("NONE");
            let ws_str = run_dir.to_string_lossy().to_string();

            // AGNOSTIC CONTEXT PROTOCOL
            cmd.env("FORGE_TASK_ID", id_tag);
            cmd.env("FORGE_WORKSPACE", &ws_str);
            cmd.env(
                "GEMINI_SYSTEM_MD",
                agent_md_path.to_string_lossy().to_string(),
            );

            let recipe_tag = recipe.to_uppercase();
            cmd.arg("--prompt").arg(format!("Wake up, Agent {}. Use 'read_task' to load your mission for task {} and begin execution.", recipe.to_uppercase(), id_tag));
            cmd.arg("--yolo");
            cmd.arg("--output-format").arg("text");
            cmd.arg("--allowed-mcp-server-names").arg("the-furnace");

            let timestamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let log_path = run_dir.join(format!("agent_{}_{}.log", recipe, timestamp));
            let err_log_path = run_dir.join(format!("agent_{}_{}_err.log", recipe, timestamp));

            let stdout_file = match std::fs::File::create(&log_path) {
                Ok(f) => f,
                Err(e) => return tool_error(format!("Failed to create log file: {}", e)),
            };
            let stderr_file = match std::fs::File::create(&err_log_path) {
                Ok(f) => f,
                Err(e) => return tool_error(format!("Failed to create error log file: {}", e)),
            };

            cmd.current_dir(&run_dir)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());

            match cmd.spawn() {
                Ok(child) => {
                    use std::io::Write;

                    struct ChildGuard {
                        child: tokio::process::Child,
                    }
                    impl Drop for ChildGuard {
                        fn drop(&mut self) {
                            #[cfg(unix)]
                            {
                                if let Some(pid) = self.child.id() {
                                    let _ = std::process::Command::new("kill")
                                        .arg("-9")
                                        .arg(format!("-{}", pid))
                                        .spawn();
                                }
                            }
                            let _ = self.child.start_kill();
                        }
                    }
                    let mut child_guard = ChildGuard { child };

                    let mut stdout_reader = Some(
                        tokio::io::BufReader::new(child_guard.child.stdout.take().unwrap()).lines(),
                    );
                    let mut stderr_reader = Some(
                        tokio::io::BufReader::new(child_guard.child.stderr.take().unwrap()).lines(),
                    );

                    let mut log_file = stdout_file;
                    let mut err_log_file = stderr_file;

                    let timeout_duration = std::time::Duration::from_secs(timeout_minutes * 60);
                    let silence_duration = std::time::Duration::from_secs(10 * 60); // 10 minutes heartbeat
                    let heartbeat_interval = std::time::Duration::from_secs(5 * 60); // 5 minutes echo

                    let start = std::time::Instant::now();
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
                                        let _ = writeln!(log_file, "{}", l);
                                        let _ = log_file.flush();
                                        eprintln!("[{}] [{}] {}", recipe_tag, id_tag, l);
                                        last_activity = std::time::Instant::now();
                                        last_heartbeat = std::time::Instant::now();
                                    }
                                    Ok(None) => stdout_reader = None,
                                    Err(_) => stdout_reader = None,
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
                                        let _ = writeln!(err_log_file, "{}", l);
                                        let _ = err_log_file.flush();
                                        eprintln!("[{}] [{}] {}", recipe_tag, id_tag, l);
                                        last_activity = std::time::Instant::now();
                                        last_heartbeat = std::time::Instant::now();
                                    }
                                    Ok(None) => stderr_reader = None,
                                    Err(_) => stderr_reader = None,
                                }
                            }
                            status = child_guard.child.wait() => {
                                let status = status.unwrap_or_else(|_| std::process::ExitStatus::default());
                                let summary_path = run_dir.join("pulse_summary.json");
                                let mut feedback = String::new();
                                if summary_path.exists()
                                    && let Ok(content) = std::fs::read_to_string(&summary_path)
                                {
                                    feedback = format!("\nPulse Summary:\n{}", content);
                                    let _ = std::fs::remove_file(&summary_path);
                                }

                                return if status.success() {
                                    tool_result(format!("Subagent {} finished{}", recipe, feedback))
                                } else {
                                    tool_error(format!(
                                        "Subagent {} failed: {}{}",
                                        recipe, status, feedback
                                    ))
                                };
                            }
                            _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {
                                if start.elapsed() >= timeout_duration {
                                    let _ = child_guard.child.kill().await;
                                    return tool_error(format!("Subagent {} Hard Timeout ({}m exceeded)", recipe, timeout_minutes));
                                }
                                if last_activity.elapsed() >= silence_duration {
                                    let _ = child_guard.child.kill().await;
                                    return tool_error(format!("Subagent {} Silence Timeout (No output for 10m)", recipe));
                                }
                                if last_heartbeat.elapsed() >= heartbeat_interval {
                                    let msg = format!("[{}] [{}] ● INFO: Heartbeat (Still working... {}m elapsed)", recipe_tag, id_tag, start.elapsed().as_secs() / 60);
                                    eprintln!("{}", msg);
                                    let _ = writeln!(err_log_file, "{}", msg);
                                    let _ = err_log_file.flush();
                                    last_heartbeat = std::time::Instant::now();
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    // Mandatory backoff on spawn failure to prevent infinite tight loops
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    tool_error(format!("Spawn failure: {}", e))
                }
            }
        }
        "mutation_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match MutationValidator::parse_summary(&path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => {
                    // Return a result containing the error instead of tool_error to prevent MCP loop
                    serde_json::json!({
                        "content": [{ "type": "text", "text": format!("Mutation report error: {}", e) }],
                        "isError": false
                    })
                }
            }
        }
        "coverage_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => {
                    serde_json::json!({
                        "content": [{ "type": "text", "text": format!("Coverage report error: {}", e) }],
                        "isError": false
                    })
                }
            }
        }
        _ => tool_error(format!("Unknown tool: {}", name)),
    }
}

fn tool_result(text: impl Into<String>) -> serde_json::Value {
    serde_json::json!({ "content": [{ "type": "text", "text": text.into() }], "isError": false })
}

fn tool_error(text: impl Into<String>) -> serde_json::Value {
    serde_json::json!({ "content": [{ "type": "text", "text": text.into() }], "isError": true })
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

    #[allow(dead_code)]
    pub fn setup_mock_goose(path: &Path, exit_code: i32, hang: bool) -> std::path::PathBuf {
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = if hang {
                format!("#!/bin/sh\nsleep 100\nexit {}", exit_code)
            } else {
                format!("#!/bin/sh\nexit {}", exit_code)
            };
            fs::write(&goose_path, script).unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        unsafe {
            std::env::set_var("FORGE_GOOSE_BINARY", &goose_path);
        }
        goose_path
    }

    #[tokio::test]
    async fn test_full_mapping_coverage() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        {
            let _guard = TEST_MUTEX.lock().unwrap();
            // 1. Setup mock agents
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            // 2. Mock gemini binary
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
        }

        let res = call_tool("subagent", &json!({"recipe":"smith", "taskId":"T1"}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());

        unsafe {
            let _guard = TEST_MUTEX.lock().unwrap();
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_subagent_with_summary() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        {
            let _guard = TEST_MUTEX.lock().unwrap();
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // Script that creates a summary file
                let script = format!(
                    "#!/bin/sh\necho '{{\"status\":\"COMPLETED\"}}' > pulse_summary.json\nexit 0"
                );
                fs::write(&gemini_path, script).unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }
        }

        let res = call_tool("subagent", &json!({"recipe":"smith", "taskId":"T1"}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Pulse Summary"));

        unsafe {
            let _guard = TEST_MUTEX.lock().unwrap();
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_subagent_malformed_summary() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        {
            let _guard = TEST_MUTEX.lock().unwrap();
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // Script that creates a MALFORMED summary file
                let script = format!(
                    "#!/bin/sh\necho '{{invalid json' > pulse_summary.json\nexit 0"
                );
                fs::write(&gemini_path, script).unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }
        }

        let res = call_tool("subagent", &json!({"recipe":"smith", "taskId":"T1"}), &path).await;
        // Should succeed and include the raw (malformed) summary text
        assert!(!res["isError"].as_bool().unwrap());
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Pulse Summary:"));
        assert!(text.contains("{invalid json"));

        unsafe {
            let _guard = TEST_MUTEX.lock().unwrap();
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_subagent_failure() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        {
            let _guard = TEST_MUTEX.lock().unwrap();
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
        }

        let res = call_tool("subagent", &json!({"recipe":"smith", "taskId":"T1"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());

        unsafe {
            let _guard = TEST_MUTEX.lock().unwrap();
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_facility_set_phase() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let res = call_tool("facility_set_phase", &json!({"phase":"BOOTSTRAPPING"}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());

        let manifest = forge_core::registry::read_manifest(&reg_dir.join("manifest.json")).unwrap();
        assert_eq!(manifest.status, forge_core::registry::ProjectPhase::Bootstrapping);
    }

    #[tokio::test]
    async fn test_ears_validate() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = call_tool("ears_validate", &json!({"text":"Ubiquitous: The system shall test."}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());

        let res2 = call_tool("ears_validate", &json!({"text":"Invalid"}), &path).await;
        assert!(res2["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_ears_validate_complex() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let res = call_tool("ears_validate", &json!({"text":"Event-driven: When event, the system shall test."}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());

        let res2 = call_tool("ears_validate", &json!({"text":"State-driven: While state, the system shall test."}), &path).await;
        assert!(!res2["isError"].as_bool().unwrap());

        let res3 = call_tool("ears_validate", &json!({"text":"Optional: Where context, the system shall test."}), &path).await;
        assert!(!res3["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_purity_check() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        // Should pass on project without purity config
        let res = call_tool("purity_check", &json!({}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_facility_sync() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let res = call_tool("facility_sync", &json!({}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_coverage_and_mutation_checks() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let lcov = "SF:src/lib.rs\nDA:1,1\nend_of_record";
        fs::write(path.join("lcov.info"), lcov).unwrap();

        let res = call_tool("coverage_check", &json!({"path":"lcov.info"}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());

        let mutation = "{\"totals\":{\"total_mutants\":10,\"killed\":8}}";
        fs::write(path.join("mutation.json"), mutation).unwrap();

        let res2 = call_tool("mutation_check", &json!({"path":"mutation.json"}), &path).await;
        assert!(!res2["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_manifest_tool_errors() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Read missing manifest
        let res = call_tool("read_manifest", &json!({"path":"missing_m.json"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());

        // 2. Write invalid manifest
        let res2 = call_tool("write_manifest", &json!({"path":"m.json", "manifest": {"project": 123}}), &path).await;
        assert!(res2["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_blueprint_and_task_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry/blueprints/B1/tasks");
        fs::create_dir_all(&reg_dir).unwrap();

        // 1. Blueprint tools
        let blueprint = json!({
            "id": "B1",
            "title": "B1",
            "specification": "S1"
        });
        let write_res = call_tool("write_blueprint", &json!({"path":"forge/registry/blueprints/B1/manifest.json", "blueprint": blueprint}), &path).await;
        assert!(!write_res["isError"].as_bool().unwrap());

        let read_res = call_tool("read_blueprint", &json!({"path":"forge/registry/blueprints/B1/manifest.json"}), &path).await;
        assert!(!read_res["isError"].as_bool().unwrap());

        // 2. Task tools
        let task = json!({
            "id": "T1",
            "blueprint": "B1",
            "title": "T1",
            "status": "READY",
            "depends_on": [],
            "blocks": [],
            "ears_requirements": []
        });
        let write_task_res = call_tool("write_task", &json!({"path":"forge/registry/blueprints/B1/tasks/T1.json", "task": task}), &path).await;
        assert!(!write_task_res["isError"].as_bool().unwrap());

        let read_task_res = call_tool("read_task", &json!({"path":"forge/registry/blueprints/B1/tasks/T1.json"}), &path).await;
        assert!(!read_task_res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_worktree_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Initialize git repo
        Command::new("git").arg("init").current_dir(&path).output().unwrap();
        Command::new("git").arg("-C").arg(&path).args(["config", "user.email", "t@e.com"]).output().unwrap();
        Command::new("git").arg("-C").arg(&path).args(["config", "user.name", "t"]).output().unwrap();
        Command::new("git").arg("-C").arg(&path).args(["commit", "--allow-empty", "-m", "i"]).output().unwrap();

        // 1. Add worktree
        let res = call_tool("add_worktree", &json!({"path":"worktree1", "branch":"test-branch"}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());
        assert!(path.join("worktree1").exists());

        // 2. Prune worktree (should fail because not merged)
        let res2 = call_tool("prune_worktree", &json!({"path":"worktree1", "mainBranch":"main"}), &path).await;
        assert!(res2["isError"].as_bool().unwrap());

        // 3. Remove worktree (force)
        let res3 = call_tool("remove_worktree", &json!({"path":"worktree1"}), &path).await;
        assert!(!res3["isError"].as_bool().unwrap());
        assert!(!path.join("worktree1").exists());
    }

    #[tokio::test]
    async fn test_purity_check_with_forbidden() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","config":{"purity":{"target_extensions":["rs"],"forbidden_patterns":["FORBIDDEN"]}},"specifications":[]}"#,
        )
        .unwrap();

        fs::create_dir_all(path.join("src")).unwrap();
        fs::write(path.join("src/lib.rs"), "fn main() { let x = \"FORBIDDEN\"; }").unwrap();

        let res = call_tool("purity_check", &json!({}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_subagent_timeout() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        {
            let _guard = TEST_MUTEX.lock().unwrap();
            let agents_dir = path.join("forge/assets/agents");
            fs::create_dir_all(&agents_dir).unwrap();
            fs::write(agents_dir.join("smith.md"), "test").unwrap();

            let bin_dir = path.join("bin");
            fs::create_dir_all(&bin_dir).unwrap();
            let gemini_path = bin_dir.join("gemini");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let script = format!(
                    "#!/bin/sh\nsleep 2\nexit 0"
                );
                fs::write(&gemini_path, script).unwrap();
                let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(&gemini_path, perms).unwrap();
            }
            unsafe {
                std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
            }
        }

        // Timeout after 0 minutes (immediate)
        let res = call_tool("subagent", &json!({"recipe":"smith", "taskId":"T1", "timeout_minutes": 0}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(res["content"][0]["text"].as_str().unwrap().contains("Timeout"));

        unsafe {
            let _guard = TEST_MUTEX.lock().unwrap();
            std::env::remove_var("FORGE_GEMINI_BINARY");
        }
    }

    #[tokio::test]
    async fn test_sanitize_tool() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Initialize git repo
        Command::new("git").arg("init").current_dir(&path).output().unwrap();
        Command::new("git").arg("-C").arg(&path).args(["config", "user.email", "t@e.com"]).output().unwrap();
        Command::new("git").arg("-C").arg(&path).args(["config", "user.name", "t"]).output().unwrap();
        Command::new("git").arg("-C").arg(&path).args(["commit", "--allow-empty", "-m", "i"]).output().unwrap();

        // Create untracked file
        let untracked = path.join("untracked.txt");
        fs::write(&untracked, "noise").unwrap();
        assert!(untracked.exists());

        let res = call_tool("sanitize", &json!({}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());
        assert!(!untracked.exists());
    }

    #[tokio::test]
    async fn test_tool_error_branches() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Read missing task
        let res = call_tool("read_task", &json!({"path":"missing.json"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());

        // 2. Write invalid task format
        let res2 = call_tool("write_task", &json!({"path":"task.json", "task": {"invalid": true}}), &path).await;
        assert!(res2["isError"].as_bool().unwrap());

        // 3. Set invalid phase
        let res3 = call_tool("facility_set_phase", &json!({"phase":"INVALID_PHASE"}), &path).await;
        assert!(res3["isError"].as_bool().unwrap());

        // 4. Read missing blueprint
        let res4 = call_tool("read_blueprint", &json!({"path":"missing_b.json"}), &path).await;
        assert!(res4["isError"].as_bool().unwrap());

        // 5. Write invalid blueprint
        let res5 = call_tool("write_blueprint", &json!({"path":"b.json", "blueprint": {"invalid": true}}), &path).await;
        assert!(res5["isError"].as_bool().unwrap());

        // 6. ears_validate with missing text
        let res6 = call_tool("ears_validate", &json!({}), &path).await;
        assert!(res6["isError"].as_bool().unwrap());

        // 7. coverage_check with missing file
        let res7 = call_tool("coverage_check", &json!({"path":"missing.info"}), &path).await;
        // returns isError: false with error in text
        assert!(!res7["isError"].as_bool().unwrap());
        assert!(res7["content"][0]["text"].as_str().unwrap().contains("Coverage report error"));

        // 8. mutation_check with missing file
        let res8 = call_tool("mutation_check", &json!({"path":"missing.json"}), &path).await;
        assert!(!res8["isError"].as_bool().unwrap());
        assert!(res8["content"][0]["text"].as_str().unwrap().contains("Mutation report error"));
    }

    #[tokio::test]
    async fn test_facility_sync_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        // manifest.json missing, so facility_sync should fail
        let res = call_tool("facility_sync", &json!({}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_purity_check_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        // manifest.json missing, so purity_check should fail
        let res = call_tool("purity_check", &json!({}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_manifest_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();

        let manifest = json!({
            "project": "T",
            "version": "1",
            "specifications": []
        });

        let write_res = call_tool("write_manifest", &json!({"path":"forge/registry/manifest.json", "manifest": manifest}), &path).await;
        assert!(!write_res["isError"].as_bool().unwrap());

        let read_res = call_tool("read_manifest", &json!({"path":"forge/registry/manifest.json"}), &path).await;
        assert!(!read_res["isError"].as_bool().unwrap());
    }
}
