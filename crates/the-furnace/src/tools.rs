use anyhow::Result;
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use serde::Serialize;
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
    ]})
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &PathBuf,
) -> serde_json::Value {
    match name {
        // Registry Tools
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
        // Workspace Tools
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
        "purity_check" => match check_purity(project_root) {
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
            let _recipe_version = arguments["recipeVersion"].as_str();
            let timeout_minutes = arguments["timeout_minutes"].as_u64();
            let fresh_context = arguments["freshContext"].as_bool().unwrap_or(false);

            // Validate recipe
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
                    let contract_header =
                        format!("Task: {}\nWorkspace: {}\n\n", id, workspace_path.display());
                    instruction = format!("{}{}", contract_header, instruction);
                    run_dir = workspace_path;
                }
            }

            // Automate extension injection
            let furnace_exe_abs = forge_core::test_utils::get_the_furnace_bin();

            let extension_arg = if let Some(path) = furnace_exe_abs {
                if path.exists() {
                    Some(format!("{} --stdio", path.to_string_lossy()))
                } else {
                    #[cfg(not(test))]
                    eprintln!(
                        "[WARNING] The-furnace binary not found at {:?}. Did you forget to 'cargo build'? Subagents will not have access to tools.",
                        path
                    );
                    None
                }
            } else {
                #[cfg(not(test))]
                eprintln!(
                    "[WARNING] Could not resolve furnace binary path. Subagents will not have access to tools."
                );
                None
            };

            // Load recipe instructions manually to avoid --recipe / -i conflict
            let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe));
            let recipe_content = std::fs::read_to_string(&recipe_path).unwrap_or_default();

            // Extract 'instructions:' from YAML (Slightly better approximation)
            let recipe_instructions = if let Some(idx) = recipe_content.find("instructions: |") {
                let content = &recipe_content[idx + 15..];
                content.trim_start_matches('\n').trim_start_matches('\r')
            } else {
                ""
            };

            let goose_bin = std::env::var("FORGE_GOOSE_BINARY").unwrap_or_else(|_| {
                #[cfg(test)]
                {
                    panic!("FORGE_GOOSE_BINARY not set in test environment. Subagent tool requires a mock.");
                }
                #[cfg(not(test))]
                "goose".to_string()
            });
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

                    #[cfg(test)]
                    let wait_res = if instruction.contains("FORCE_WAIT_ERROR") {
                        Ok(Err(std::io::Error::other("Mock error")))
                    } else {
                        wait_res
                    };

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
                            tool_error(format!(
                                "Subagent {} timed out after {} minutes",
                                recipe,
                                timeout_minutes.unwrap_or(5)
                            ))
                        }
                    }
                }
                Err(e) => tool_error(format!("Failed to spawn subagent: {}", e)),
            }
        }
        "coverage_check" => {
            let path_str = arguments["path"].as_str().unwrap_or_default();
            let path = Path::new(path_str);
            let full_path = if path.is_absolute() {
                path.to_path_buf()
            } else {
                project_root.join(path)
            };

            match parse_lcov(&full_path) {
                Ok(report) => tool_result(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => tool_error(format!("Error parsing coverage: {}", e)),
            }
        }
        _ => tool_error(format!("Unknown tool: {}", name)),
    }
}

fn tool_result(text: impl Into<String>) -> serde_json::Value {
    serde_json::json!({
        "content": [{ "type": "text", "text": text.into() }],
        "isError": false
    })
}

fn tool_error(text: impl Into<String>) -> serde_json::Value {
    serde_json::json!({
        "content": [{ "type": "text", "text": text.into() }],
        "isError": true
    })
}

fn check_purity(project_root: &Path) -> Result<()> {
    let pure_dir = project_root.join("crates/forge-core/src/pure");
    if !pure_dir.exists() {
        return Ok(());
    }

    let forbidden = [
        "std::fs",
        "std::net",
        "std::process",
        "std::env",
        "Command::new",
        "File::",
        "println!",
        "eprintln!",
    ];

    for entry in std::fs::read_dir(pure_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let content = std::fs::read_to_string(&path)?;
            for pattern in &forbidden {
                if content.contains(pattern) {
                    anyhow::bail!(
                        "Forbidden pattern '{}' detected in Pure Core module: {}",
                        pattern,
                        path.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
            }
        }
    }

    Ok(())
}

#[derive(Serialize)]
pub struct CoverageReport {
    pub total_lines: u64,
    pub covered_lines: u64,
    pub percentage: f64,
}

fn parse_lcov(path: &Path) -> Result<CoverageReport> {
    let content = std::fs::read_to_string(path)?;
    let mut total_lines = 0;
    let mut covered_lines = 0;

    for line in content.lines() {
        if let Some(stripped) = line.strip_prefix("LF:") {
            total_lines += stripped.parse::<u64>().unwrap_or(0);
        } else if let Some(stripped) = line.strip_prefix("LH:") {
            covered_lines += stripped.parse::<u64>().unwrap_or(0);
        }
    }

    let percentage = if total_lines > 0 {
        (covered_lines as f64 / total_lines as f64) * 100.0
    } else {
        0.0
    };

    Ok(CoverageReport {
        total_lines,
        covered_lines,
        percentage,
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

    pub fn setup_mock_goose(path: &Path, exit_code: i32) -> std::path::PathBuf {
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, format!("#!/bin/sh\nexit {}", exit_code)).unwrap();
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

    #[test]
    fn test_list_tools_includes_subagent() {
        let tool_list = list_tools();
        assert!(
            tool_list["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["name"] == "subagent")
        );
    }

    #[tokio::test]
    async fn test_coverage_check_tool() {
        let temp = tempdir().unwrap();
        let lcov_path = temp.path().join("lcov.info");
        std::fs::write(&lcov_path, "LF:100\nLH:80\n").unwrap();

        let result = call_tool(
            "coverage_check",
            &json!({"path": lcov_path.to_str().unwrap()}),
            &temp.path().to_path_buf(),
        )
        .await;
        assert!(!result["isError"].as_bool().unwrap());
        let content = result["content"][0]["text"].as_str().unwrap();
        assert!(content.contains("\"percentage\": 80.0"));
    }

    #[test]
    fn test_parse_lcov_fail() {
        let path = std::path::Path::new("/non/existent/path");
        let result = parse_lcov(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_lcov_no_prefixes() {
        let temp = tempdir().unwrap();
        let lcov_path = temp.path().join("lcov.info");
        std::fs::write(&lcov_path, "not prefix\n").unwrap();
        let result = parse_lcov(&lcov_path).unwrap();
        assert_eq!(result.total_lines, 0);
    }

    #[tokio::test]
    async fn test_registry_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let manifest_path = path.join("manifest.json");

        // write_manifest
        let manifest_json = json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": []
        });
        let res = call_tool(
            "write_manifest",
            &json!({"path": manifest_path.to_str().unwrap(), "manifest": manifest_json}),
            &path,
        )
        .await;
        if res["isError"].as_bool().unwrap() {
            panic!("write_manifest error: {}", res["content"][0]["text"]);
        }
        assert!(!res["isError"].as_bool().unwrap());

        // read_manifest
        let res = call_tool(
            "read_manifest",
            &json!({"path": manifest_path.to_str().unwrap()}),
            &path,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());

        // blueprint and task tools
        let b_path = path.join("blueprint.json");
        let b_json = json!({
            "id": "B1",
            "title": "B1",
            "specification": "S1.md",
            "status": "PROPOSED",
            "tasks": []
        });
        let res = call_tool(
            "write_blueprint",
            &json!({"path": b_path.to_str().unwrap(), "blueprint": b_json}),
            &path,
        )
        .await;
        if res["isError"].as_bool().unwrap() {
            panic!("write_blueprint error: {}", res["content"][0]["text"]);
        }

        let res = call_tool(
            "read_blueprint",
            &json!({"path": b_path.to_str().unwrap()}),
            &path,
        )
        .await;
        if res["isError"].as_bool().unwrap() {
            panic!("read_blueprint error: {}", res["content"][0]["text"]);
        }

        let t_path = path.join("task.json");
        let t_json = json!({
            "id": "T1",
            "blueprint": "B1",
            "title": "T1",
            "status": "READY",
            "depends_on": [],
            "blocks": [],
            "ears_requirements": []
        });
        let res = call_tool(
            "write_task",
            &json!({"path": t_path.to_str().unwrap(), "task": t_json}),
            &path,
        )
        .await;
        if res["isError"].as_bool().unwrap() {
            panic!("write_task error: {}", res["content"][0]["text"]);
        }

        let res = call_tool(
            "read_task",
            &json!({"path": t_path.to_str().unwrap()}),
            &path,
        )
        .await;
        if res["isError"].as_bool().unwrap() {
            panic!("read_task error: {}", res["content"][0]["text"]);
        }
    }

    #[tokio::test]
    async fn test_workspace_tools() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup git repo
        Command::new("git")
            .arg("init")
            .current_dir(&path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let wt_path = path.join("wt1");

        // add_worktree
        let res = call_tool(
            "add_worktree",
            &json!({"branch": "b1", "path": wt_path.to_str().unwrap()}),
            &path,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());

        // Make an unmerged commit on b1
        fs::write(wt_path.join("unmerged.txt"), "unmerged").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&wt_path)
            .args(["add", "unmerged.txt"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(&wt_path)
            .args(["commit", "-m", "unmerged"])
            .output()
            .unwrap();

        // sanitize
        let res = call_tool("sanitize", &json!({}), &path).await;
        assert!(!res["isError"].as_bool().unwrap());

        // prune_worktree (should fail if not merged)
        let res = call_tool(
            "prune_worktree",
            &json!({"path": wt_path.to_str().unwrap(), "mainBranch": "main"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // Merge b1 into main to test success
        Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["merge", "b1"])
            .output()
            .unwrap();

        // Now prune should succeed
        let res = call_tool(
            "prune_worktree",
            &json!({"path": wt_path.to_str().unwrap(), "mainBranch": "main"}),
            &path,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());

        // add another worktree to test remove_worktree success
        let wt2_path = path.join("wt2");
        call_tool(
            "add_worktree",
            &json!({"branch": "b2", "path": wt2_path.to_str().unwrap()}),
            &path,
        )
        .await;
        let res = call_tool(
            "remove_worktree",
            &json!({"path": wt2_path.to_str().unwrap()}),
            &path,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_tool() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create workspace to cover lines 267-270
        let workspace_path = path.join("forge/workspaces/T1");
        fs::create_dir_all(&workspace_path).unwrap();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        setup_mock_goose(&path, 0);

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_unknown_tool() {
        let temp = tempdir().unwrap();
        let res = call_tool("unknown", &json!({}), &temp.path().to_path_buf()).await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_tool_error_paths() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // read_manifest error
        let res = call_tool("read_manifest", &json!({"path": "nonexistent.json"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading manifest")
        );

        // write_manifest error (invalid JSON)
        let res = call_tool(
            "write_manifest",
            &json!({"path": "m.json", "manifest": {"invalid": true}}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Invalid manifest format")
        );

        // write_manifest error (invalid path)
        let manifest_json = json!({"project": "P", "version": "1", "specifications": []});
        let res = call_tool(
            "write_manifest",
            &json!({"path": "/invalid/path/m.json", "manifest": manifest_json}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error writing manifest")
        );

        // read_blueprint error
        let res = call_tool(
            "read_blueprint",
            &json!({"path": "nonexistent.json"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading blueprint")
        );

        // write_blueprint error (invalid JSON)
        let res = call_tool(
            "write_blueprint",
            &json!({"path": "b.json", "blueprint": {"invalid": true}}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Invalid blueprint format")
        );

        // write_blueprint error (invalid path)
        let b_json = json!({"id": "B1", "title": "T", "specification": "S.md"});
        let res = call_tool(
            "write_blueprint",
            &json!({"path": "/invalid/path/b.json", "blueprint": b_json}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error writing blueprint")
        );

        // read_task error
        let res = call_tool("read_task", &json!({"path": "nonexistent.json"}), &path).await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading task")
        );

        // write_task error (invalid JSON)
        let res = call_tool(
            "write_task",
            &json!({"path": "t.json", "task": {"invalid": true}}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Invalid task format")
        );

        // write_task error (invalid path)
        let t_json = json!({"id": "T1", "blueprint": "B1", "title": "T", "status": "READY", "depends_on": [], "blocks": [], "ears_requirements": []});
        let res = call_tool(
            "write_task",
            &json!({"path": "/invalid/path/t.json", "task": t_json}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error writing task")
        );

        // add_worktree error (invalid path)
        let res = call_tool(
            "add_worktree",
            &json!({"branch": "b1", "path": "/invalid/path/here"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // remove_worktree error (invalid path)
        let res = call_tool(
            "remove_worktree",
            &json!({"path": "/invalid/path/here"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // coverage_check error (nonexistent file)
        let res = call_tool(
            "coverage_check",
            &json!({"path": "nonexistent.info"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());

        // coverage_check empty
        let lcov_path = path.join("empty.info");
        fs::write(&lcov_path, "TN:\nSF:file.rs\nend_of_record\n").unwrap();
        let res = call_tool(
            "coverage_check",
            &json!({"path": lcov_path.to_str().unwrap()}),
            &path,
        )
        .await;
        assert!(!res["isError"].as_bool().unwrap());

        // subagent error (invalid recipe)
        let res = call_tool(
            "subagent",
            &json!({"recipe": "invalid_recipe", "instruction": "do", "taskId": "T1"}),
            &path,
        )
        .await;
        assert!(res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_spawn_failure() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        unsafe {
            std::env::set_var("FORGE_GOOSE_BINARY", "/non/existent/path");
        }

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Failed to spawn subagent")
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_wait_failure() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        setup_mock_goose(&path, 0);

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "FORCE_WAIT_ERROR",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Failed to wait for subagent")
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_timeout() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        // Mock goose that hangs
        let bin_dir = path.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&goose_path, "#!/bin/sh\nsleep 10").unwrap();
            let mut perms = fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&goose_path, perms).unwrap();
        }
        #[cfg(windows)]
        fs::write(&goose_path.with_extension("bat"), "@timeout /t 10").unwrap();

        unsafe {
            std::env::set_var("FORGE_GOOSE_BINARY", &goose_path);
        }

        // Call tool with a 0-minute timeout (should time out immediately)
        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1",
                "timeout_minutes": 0
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("timed out after 0 minutes")
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_no_instructions() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe WITHOUT instructions block
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "name: smith").unwrap();

        setup_mock_goose(&path, 0);

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_failure() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        setup_mock_goose(&path, 1);

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(res["isError"].as_bool().unwrap());
        assert!(
            res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("failed with status")
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_path_exists_not_exe() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        setup_mock_goose(&path, 0);

        // Create a directory where the binary should be to make path.exists() true but it's not a file
        let fake_bin = path.join("not_a_file");
        fs::create_dir(&fake_bin).unwrap();

        let old_val = std::env::var("FORGE_FURNACE_BINARY").ok();
        unsafe {
            std::env::set_var("FORGE_FURNACE_BINARY", fake_bin.to_str().unwrap());
        }

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            if let Some(val) = old_val {
                std::env::set_var("FORGE_FURNACE_BINARY", val);
            } else {
                std::env::remove_var("FORGE_FURNACE_BINARY");
            }
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_none_furnace_path() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        setup_mock_goose(&path, 0);

        // Ensure we don't find it
        let old_val = std::env::var("FORGE_FURNACE_BINARY").ok();
        unsafe {
            std::env::set_var("FORGE_FURNACE_BINARY", "/dev/null/not_exists");
        }

        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            if let Some(val) = old_val {
                std::env::set_var("FORGE_FURNACE_BINARY", val);
            } else {
                std::env::remove_var("FORGE_FURNACE_BINARY");
            }
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }

        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn test_subagent_no_furnace_bin() {
        let _guard = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Create mock recipe
        let recipe_dir = path.join(".goose/recipes");
        fs::create_dir_all(&recipe_dir).unwrap();
        fs::write(recipe_dir.join("smith.yaml"), "instructions: |").unwrap();

        setup_mock_goose(&path, 0);

        // We can't easily force get_the_furnace_bin() to return None,
        // but we can ensure the current environment doesn't have it in the expected relative path.
        // Actually, we are in a sandbox tempdir, so it won't find it.
        let res = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "do work",
                "taskId": "T1"
            }),
            &path,
        )
        .await;

        unsafe {
            std::env::remove_var("FORGE_GOOSE_BINARY");
        }
        assert!(!res["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_ears_validate_tool() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        let result = call_tool(
            "ears_validate",
            &json!({"text": "Ubiquitous: The system shall work."}),
            &path,
        )
        .await;
        assert!(!result["isError"].as_bool().unwrap());
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Valid")
        );

        let result = call_tool(
            "ears_validate",
            &json!({"text": "Invalid requirement"}),
            &path,
        )
        .await;
        assert!(result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_facility_sync_tool() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup minimal project for sync
        let manifest_dir = path.join("forge/registry");
        std::fs::create_dir_all(&manifest_dir).unwrap();
        let manifest = json!({
            "project": "Test",
            "version": "0.1.0",
            "specifications": []
        });
        std::fs::write(manifest_dir.join("manifest.json"), manifest.to_string()).unwrap();

        let result = call_tool("facility_sync", &json!({}), &path).await;
        assert!(!result["isError"].as_bool().unwrap());
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("complete")
        );
    }

    #[tokio::test]
    async fn test_purity_check_tool() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();

        // Setup pure core directory
        let pure_dir = path.join("crates/forge-core/src/pure");
        std::fs::create_dir_all(&pure_dir).unwrap();

        // 1. Success case
        std::fs::write(pure_dir.join("valid.rs"), "pub fn work() {}").unwrap();
        let result = call_tool("purity_check", &json!({}), &path).await;
        assert!(!result["isError"].as_bool().unwrap());

        // 2. Failure case (std::fs)
        std::fs::write(pure_dir.join("invalid.rs"), "use std::fs; pub fn fail() {}").unwrap();
        let result = call_tool("purity_check", &json!({}), &path).await;
        assert!(result["isError"].as_bool().unwrap());
        assert!(result["content"][0]["text"].as_str().unwrap().contains("std::fs"));
    }
}
