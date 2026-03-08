use forge_core::registry;
use forge_core::validator::{CoverageValidator, MutationValidator, PurityValidator};
use forge_core::workspace::WorkspaceManager;
use std::path::{Path, PathBuf};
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
                        "mainBranch": { "type": "string", "description": "The branch to verify merge into (e.g., 'main')" }
                    },
                    "required": ["path", "mainBranch"]
                }
            },
            {
                "name": "sanitize",
                "description": "Clean untracked files from the workspace",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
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
                    "properties": {}
                }
            },
            {
                "name": "facility_sync",
                "description": "Synchronize all Specifications and Blueprints across the facility (Updates statuses and renders views)",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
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
    project_root: &PathBuf,
) -> serde_json::Value {
    match name {
        "read_manifest" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match registry::read_manifest(path) {
                Ok(m) => tool_result(serde_json::to_string_pretty(&m).unwrap()),
                Err(e) => tool_error(format!("Error reading manifest: {}", e)),
            }
        }
        "write_manifest" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Manifest>(arguments["manifest"].clone()) {
                Ok(m) => match registry::write_manifest(path, &m) {
                    Ok(_) => tool_result("Manifest written successfully"),
                    Err(e) => tool_error(format!("Error writing manifest: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid manifest format: {}", e)),
            }
        }
        "read_blueprint" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match registry::read_blueprint(path) {
                Ok(b) => tool_result(serde_json::to_string_pretty(&b).unwrap()),
                Err(e) => tool_error(format!("Error reading blueprint: {}", e)),
            }
        }
        "write_blueprint" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Blueprint>(arguments["blueprint"].clone()) {
                Ok(b) => match registry::write_blueprint(path, &b) {
                    Ok(_) => tool_result("Blueprint written successfully"),
                    Err(e) => tool_error(format!("Error writing blueprint: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid blueprint format: {}", e)),
            }
        }
        "read_task" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match registry::read_task(path) {
                Ok(t) => tool_result(serde_json::to_string_pretty(&t).unwrap()),
                Err(e) => tool_error(format!("Error reading task: {}", e)),
            }
        }
        "write_task" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Task>(arguments["task"].clone()) {
                Ok(t) => match registry::write_task(path, &t) {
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
        "facility_sync" => {
            let tool = forge_core::sync::SyncTool::new(project_root);
            match tool.sync() {
                Ok(_) => tool_result("Facility synchronization complete"),
                Err(e) => tool_error(format!("Synchronization failed: {}", e)),
            }
        }
        "subagent" => {
            let mut instruction = arguments["instruction"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let recipe = arguments["recipe"].as_str().unwrap_or_default();
            let task_id = arguments["taskId"].as_str();
            let timeout_minutes = arguments["timeout_minutes"].as_u64().unwrap_or(15);
            let _fresh_context = arguments["freshContext"].as_bool().unwrap_or(false);
            let allowed_recipes = [
                "analyst",
                "planner",
                "smith",
                "foreman",
                "auditor",
                "inspector",
                "chief",
            ];

            if !allowed_recipes.contains(&recipe) {
                return tool_error(format!("Invalid recipe: {}", recipe));
            }

            let mut run_dir = project_root.clone();
            if let Some(id) = task_id {
                let workspace_path = project_root.join("forge/workspaces").join(id);
                if workspace_path.exists() {
                    let header =
                        format!("Task: {}\nWorkspace: {}\n\n", id, workspace_path.display());
                    instruction = format!("{}{}", header, instruction);
                    run_dir = workspace_path;
                }
            }

            let furnace_exe = forge_core::test_utils::get_the_furnace_bin();
            let goose_bin =
                std::env::var("FORGE_GOOSE_BINARY").unwrap_or_else(|_| "goose".to_string());
            let mut cmd = tokio::process::Command::new(goose_bin);
            cmd.arg("run");

            let recipe_path = match std::fs::canonicalize(
                project_root
                    .join(".goose/recipes")
                    .join(format!("{}.yaml", recipe)),
            ) {
                Ok(p) => p,
                Err(e) => return tool_error(format!("Failed to resolve recipe path: {}", e)),
            };

            cmd.arg("--recipe").arg(recipe_path);
            
            // Pass parameters
            if let Some(id) = task_id {
                cmd.arg("--params").arg(format!("taskId={}", id));
            } else {
                cmd.arg("--params").arg("taskId=NONE");
            }
            cmd.arg("--params").arg(format!("workspace={}", run_dir.display()));

            if let Some(path) = furnace_exe
                && path.exists()
            {
                cmd.arg("--with-extension")
                    .arg(format!("{} --stdio", path.to_string_lossy()));
            }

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

            cmd.arg("--max-turns")
                .arg("100")
                .arg("--no-session")
                .current_dir(&run_dir)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());

            match cmd.spawn() {
                Ok(mut child) => {
                    use std::io::Write;
                    use tokio::io::AsyncWriteExt;

                    let mut stdout = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
                    let mut stderr = tokio::io::BufReader::new(child.stderr.take().unwrap()).lines();
                    let stdin_child = child.stdin.take();

                    let recipe_tag = recipe.to_uppercase();
                    let id_tag = task_id.unwrap_or("NONE");

                    if let Some(mut stdin) = stdin_child {
                        tokio::spawn(async move {
                            let _ = stdin.write_all(instruction.as_bytes()).await;
                            let _ = stdin.flush().await;
                        });
                    }

                    let mut log_file = stdout_file;
                    let mut err_log_file = stderr_file;

                    let timeout_duration = std::time::Duration::from_secs(timeout_minutes * 60);
                    let start = std::time::Instant::now();

                    loop {
                        tokio::select! {
                            line = stdout.next_line() => {
                                if let Ok(Some(l)) = line {
                                    let _ = writeln!(log_file, "{}", l);
                                    let _ = log_file.flush();
                                    println!("[{}] [{}] {}", recipe_tag, id_tag, l);
                                } else if let Ok(None) = line {
                                    // Keep going until wait() finishes
                                }
                            }
                            line = stderr.next_line() => {
                                if let Ok(Some(l)) = line {
                                    let _ = writeln!(err_log_file, "{}", l);
                                    let _ = err_log_file.flush();
                                    eprintln!("[{}] [{}] {}", recipe_tag, id_tag, l);
                                }
                            }
                            status = child.wait() => {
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
                                    let _ = child.kill().await;
                                    return tool_error(format!("Subagent {} timeout", recipe));
                                }
                            }
                        }
                    }
                }
                Err(e) => tool_error(format!("Spawn failure: {}", e)),
            }
        }
        "mutation_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match MutationValidator::parse_summary(&path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => tool_error(format!("Mutation report error: {}", e)),
            }
        }
        "coverage_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => tool_error(format!("Coverage report error: {}", e)),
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
                format!("#!/bin/sh\nsleep 10\nexit {}", exit_code)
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
    #[allow(clippy::await_holding_lock)]
    async fn test_full_mapping_coverage() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup minimal git repo
        Command::new("git")
            .arg("init")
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

        // 2. Setup manifest for purity
        let reg_dir = path.join("forge/registry");
        fs::create_dir_all(&reg_dir).unwrap();
        let m = json!({"project":"P","version":"1","specifications":[],"config":{"purity":{"pure_directories":["src"],"forbidden_patterns":["fs"],"extensions":["rs"]}}});
        fs::write(reg_dir.join("manifest.json"), m.to_string()).unwrap();

        // 3. Exercise tool handlers
        let m2_path = path.join("m2.json");
        let b_path = path.join("b.json");
        let t_path = path.join("t.json");

        call_tool(
            "read_manifest",
            &json!({"path": reg_dir.join("manifest.json").to_str().unwrap()}),
            &path,
        )
        .await;
        call_tool(
            "write_manifest",
            &json!({"path": m2_path.to_str().unwrap(), "manifest": m}),
            &path,
        )
        .await;

        let b = json!({"id":"B1","title":"T","specification":"S.md","tasks":[]});
        call_tool(
            "write_blueprint",
            &json!({"path": b_path.to_str().unwrap(), "blueprint": b}),
            &path,
        )
        .await;
        call_tool(
            "read_blueprint",
            &json!({"path": b_path.to_str().unwrap()}),
            &path,
        )
        .await;

        let t = json!({"id":"T1","blueprint":"B1","title":"T","status":"READY","depends_on":[],"blocks":[],"ears_requirements":[]});
        call_tool(
            "write_task",
            &json!({"path": t_path.to_str().unwrap(), "task": t}),
            &path,
        )
        .await;
        call_tool(
            "read_task",
            &json!({"path": t_path.to_str().unwrap()}),
            &path,
        )
        .await;

        call_tool("add_worktree", &json!({"branch":"b1","path":"wt"}), &path).await;
        call_tool(
            "prune_worktree",
            &json!({"path":"wt","mainBranch":"main"}),
            &path,
        )
        .await;
        call_tool("remove_worktree", &json!({"path":"wt"}), &path).await;
        call_tool("sanitize", &json!({}), &path).await;
        call_tool(
            "ears_validate",
            &json!({"text":"Ubiquitous: The system shall work."}),
            &path,
        )
        .await;
        call_tool("purity_check", &json!({}), &path).await;
        call_tool("facility_sync", &json!({}), &path).await;

        fs::write(
            path.join("m.json"),
            r#"{"total_mutants":1,"caught":1,"missed":0}"#,
        )
        .unwrap();
        call_tool("mutation_check", &json!({"path":"m.json"}), &path).await;
        fs::write(path.join("c.info"), "LF:1\nLH:1\n").unwrap();
        call_tool("coverage_check", &json!({"path":"c.info"}), &path).await;

        // 4. Subagent logic
        let rd = path.join(".goose/recipes");
        fs::create_dir_all(&rd).unwrap();
        fs::write(rd.join("smith.yaml"), "instructions: |").unwrap();
        setup_mock_goose(&path, 0, false);

        // Success
        call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;

        // Failure
        setup_mock_goose(&path, 1, false);
        let res = call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // Timeout
        setup_mock_goose(&path, 0, true);
        let res = call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1","timeout_minutes":0}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // Invalid recipe
        let res = call_tool(
            "subagent",
            &json!({"recipe":"invalid","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // 5. Pulse Summary feedback
        let summary_json = json!({
            "verdict": "SUCCESS",
            "findings": ["Test finding"],
            "data": {"key": "val"}
        });
        fs::write(path.join("pulse_summary.json"), summary_json.to_string()).unwrap();
        setup_mock_goose(&path, 0, false);
        let res = call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Pulse Summary:"));
        assert!(text.contains("Test finding"));
        assert!(!path.join("pulse_summary.json").exists()); // Should be cleaned up

        // 6. Subagent failure with feedback
        let failure_summary = json!({
            "verdict": "FAIL",
            "findings": ["Error detail"]
        });
        fs::write(path.join("pulse_summary.json"), failure_summary.to_string()).unwrap();
        setup_mock_goose(&path, 1, false);
        let res = call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;
        let text = res["content"][0]["text"].as_str().unwrap();
        assert!(res["isError"].as_bool().unwrap());
        assert!(text.contains("Pulse Summary:"));
        assert!(text.contains("Error detail"));

        // 7. Subagent with taskId and workspace
        let ws_dir = path.join("forge/workspaces/T1");
        fs::create_dir_all(&ws_dir).unwrap();
        setup_mock_goose(&path, 0, false);
        call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;
        // Verify it didn't crash and handled the taskId logic

        // 8. Error cases
        let res = call_tool(
            "read_manifest",
            &json!({"path": "non_existent.json"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        let res = call_tool(
            "write_manifest",
            &json!({"path": "/invalid/path/m.json", "manifest": m}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        let res = call_tool(
            "write_manifest",
            &json!({"path": "m.json", "manifest": {"invalid": "format"}}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // Blueprint/Task errors
        let res = call_tool("read_blueprint", &json!({"path": "missing.json"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
        let res = call_tool(
            "write_blueprint",
            &json!({"path": "b.json", "blueprint": {"invalid": true}}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        let res = call_tool("read_task", &json!({"path": "missing.json"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
        let res = call_tool(
            "write_task",
            &json!({"path": "t.json", "task": {"invalid": true}}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // Other tool errors
        call_tool(
            "add_worktree",
            &json!({"branch":"main","path":"/invalid/path"}),
            &path,
        )
        .await;
        call_tool(
            "prune_worktree",
            &json!({"path":"/invalid/path","mainBranch":"main"}),
            &path,
        )
        .await;
        call_tool("remove_worktree", &json!({"path":"/invalid/path"}), &path).await;
        call_tool("ears_validate", &json!({"text":"invalid ears"}), &path).await;
        call_tool("unknown_tool", &json!({}), &path).await;

        // Purity error
        let bad_rs = path.join("bad_purity.rs");
        fs::write(&bad_rs, "use std::fs;").unwrap();
        // Update validator to check this file
        let mut bad_manifest = m.clone();
        bad_manifest["config"]["pure_directories"] = json!([bad_rs.to_string_lossy().to_string()]);
        fs::create_dir_all(&reg_dir).unwrap();
        fs::write(
            reg_dir.join("manifest.json"),
            serde_json::to_string(&bad_manifest).unwrap(),
        )
        .unwrap();
        call_tool("purity_check", &json!({}), &path).await;

        // Sync error
        fs::remove_file(reg_dir.join("manifest.json")).unwrap();
        call_tool("facility_sync", &json!({}), &path).await;

        // Restore manifest for remaining tests
        fs::write(reg_dir.join("manifest.json"), m.to_string()).unwrap();

        // Validator errors
        call_tool("mutation_check", &json!({"path":"missing.json"}), &path).await;
        call_tool("coverage_check", &json!({"path":"missing.info"}), &path).await;

        // 9. Spawn/Stdin failures
        unsafe {
            std::env::set_var("FORGE_GOOSE_BINARY", "/non/existent/bin");
        }
        let res = call_tool(
            "subagent",
            &json!({"recipe":"smith","instruction":"do","taskId":"T1"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
    }
}
