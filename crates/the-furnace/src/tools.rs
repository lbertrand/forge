use forge_core::registry;
use forge_core::validator::{CoverageValidator, MutationValidator, PurityValidator};
use forge_core::workspace::WorkspaceManager;
use std::path::{Path, PathBuf};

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
                        "instruction": { "type": "string" },
                        "taskId": { "type": "string" },
                        "recipeVersion": { "type": "string" },
                        "timeout_minutes": { "type": "integer", "description": "Maximum execution time in minutes" },
                        "freshContext": { "type": "boolean", "description": "If true, the sub-agent will receive a clean context window (RE-28)" }
                    },
                    "required": ["recipe", "instruction", "taskId"]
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
                Ok(_) => tool_result(format!(
                    "Worktree at path {} pruned safely (verified merge into {})",
                    path, main_branch
                )),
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
            Ok(_) => tool_result("Pure Core is verified (No side-effects detected)"),
            Err(e) => tool_error(format!("Architectural Purity Violation: {}", e)),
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
            let timeout_minutes = arguments["timeout_minutes"].as_u64();
            let fresh_context = arguments["freshContext"].as_bool().unwrap_or(false);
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
                    let contract_header = format!(
                        "Task: {}
Workspace: {}

",
                        id,
                        workspace_path.display()
                    );
                    instruction = format!("{}{}", contract_header, instruction);
                    run_dir = workspace_path;
                }
            }
            let furnace_exe_abs = forge_core::test_utils::get_the_furnace_bin();
            let extension_arg = if let Some(path) = furnace_exe_abs {
                if path.exists() {
                    Some(format!("{} --stdio", path.to_string_lossy()))
                } else {
                    None
                }
            } else {
                None
            };
            let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe));
            let recipe_content = std::fs::read_to_string(&recipe_path).unwrap_or_default();
            let recipe_instructions = if let Some(idx) = recipe_content.find("instructions: |") {
                let content = &recipe_content[idx + 15..];
                content.trim_start_matches('\n').trim_start_matches('\r')
            } else {
                ""
            };
            let goose_bin =
                std::env::var("FORGE_GOOSE_BINARY").unwrap_or_else(|_| "goose".to_string());
            let mut cmd = tokio::process::Command::new(goose_bin);
            cmd.arg("run");
            if !fresh_context {
                cmd.arg("-i").arg("-");
            }
            cmd.arg("--system").arg(recipe_instructions);
            if let Some(ext) = &extension_arg {
                cmd.arg("--with-extension").arg(ext);
            }
            cmd.arg("--max-turns")
                .arg("100")
                .arg("--no-session")
                .current_dir(run_dir)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit());
            match cmd.spawn() {
                Ok(mut child) => {
                    use tokio::io::AsyncWriteExt;
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(instruction.as_bytes()).await;
                    }
                    let timeout = std::time::Duration::from_secs(timeout_minutes.unwrap_or(5) * 60);
                    let wait_res = tokio::time::timeout(timeout, child.wait()).await;
                    match wait_res {
                        Ok(Ok(status)) => {
                            if status.success() {
                                tool_result(format!("Subagent {} finished successfully", recipe))
                            } else {
                                tool_error(format!(
                                    "Subagent {} failed with status: {}",
                                    recipe, status
                                ))
                            }
                        }
                        Ok(Err(e)) => tool_error(format!("Failed to wait for subagent: {}", e)),
                        Err(_) => {
                            let _ = child.kill().await;
                            tool_error(format!("Subagent {} timed out", recipe))
                        }
                    }
                }
                Err(e) => tool_error(format!("Failed to spawn subagent: {}", e)),
            }
        }
        "mutation_check" => {
            let path_str = arguments["path"].as_str().unwrap_or_default();
            let path = project_root.join(path_str);
            match MutationValidator::parse_summary(&path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => tool_error(format!("Error parsing mutation report: {}", e)),
            }
        }
        "coverage_check" => {
            let path_str = arguments["path"].as_str().unwrap_or_default();
            let path = project_root.join(path_str);
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => tool_error(format!("Error parsing coverage: {}", e)),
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
    use std::sync::Mutex;
    use tempfile::tempdir;
    static TEST_MUTEX: Mutex<()> = Mutex::new(());

    #[allow(dead_code)]
    pub fn setup_mock_goose(path: &Path, exit_code: i32) -> std::path::PathBuf {
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(
                &goose_path,
                format!(
                    "#!/bin/sh
exit {}",
                    exit_code
                ),
            )
            .unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        fs::write(
            &goose_path.with_extension("bat"),
            format!("@exit /b {}", exit_code),
        )
        .unwrap();
        unsafe {
            std::env::set_var("FORGE_GOOSE_BINARY", &goose_path);
        }
        goose_path
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_ears_validate_tool() {
        let temp = tempdir().unwrap();
        let result = call_tool(
            "ears_validate",
            &json!({"text": "Ubiquitous: The system shall work."}),
            &temp.path().to_path_buf(),
        )
        .await;
        assert!(!result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_purity_check_tool() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let manifest_dir = path.join("forge/registry");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest = json!({"project": "Test", "version": "0.1.0", "config": {"purity": {"pure_directories": ["src/pure"], "forbidden_patterns": ["std::fs"], "extensions": ["rs"]}}, "specifications": []});
        fs::write(manifest_dir.join("manifest.json"), manifest.to_string()).unwrap();
        let pure_dir = path.join("src/pure");
        fs::create_dir_all(&pure_dir).unwrap();
        fs::write(pure_dir.join("valid.rs"), "pub fn work() {}").unwrap();
        let result = call_tool("purity_check", &json!({}), &path).await;
        assert!(!result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_mutation_check_tool() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // 1. Setup Mock Mutation Report
        let report_path = path.join("mutants.json");
        let report_json = json!({
            "total_mutants": 100,
            "caught": 95,
            "missed": 5
        });
        std::fs::write(&report_path, report_json.to_string()).unwrap();

        let result = call_tool("mutation_check", &json!({"path": "mutants.json"}), &path).await;

        assert!(!result["isError"].as_bool().unwrap());
        let content = result["content"][0]["text"].as_str().unwrap();
        assert!(content.contains("\"percentage\": 95.0"));
    }
}
