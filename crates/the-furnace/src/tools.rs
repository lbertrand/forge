use anyhow::Result;
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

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
                    "recipeVersion": { "type": "string" }
                },
                "required": ["recipe", "instruction", "taskId"]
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

pub fn call_tool(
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
        "subagent" => {
            let mut instruction = arguments["instruction"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let recipe = arguments["recipe"].as_str().unwrap_or_default();
            let task_id = arguments["taskId"].as_str();
            let _recipe_version = arguments["recipeVersion"].as_str();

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
            let furnace_exe_abs = if let Ok(mut exe) = std::env::current_exe() {
                exe.set_file_name("the-furnace");
                if exe.exists() {
                    std::fs::canonicalize(exe).ok()
                } else {
                    // Fallback: search in PATH
                    Some(PathBuf::from("the-furnace"))
                }
            } else {
                Some(PathBuf::from("the-furnace"))
            };

            let extension_arg = if let Some(path) = furnace_exe_abs {
                format!("{} --stdio", path.to_string_lossy())
            } else {
                "the-furnace --stdio".to_string()
            };

            let child = Command::new("goose")
                .arg("run")
                .arg("--recipe")
                .arg(recipe)
                .arg("--with-extension")
                .arg(extension_arg)
                .arg("--no-session")
                .current_dir(run_dir)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit())
                .spawn();

            match child {
                Ok(mut child) => {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(instruction.as_bytes());
                    }
                    match child.wait() {
                        Ok(status) => {
                            if status.success() {
                                tool_result(format!("Subagent {} finished successfully", recipe))
                            } else {
                                tool_error(format!(
                                    "Subagent {} failed with status: {}",
                                    recipe, status
                                ))
                            }
                        }
                        Err(e) => tool_error(format!("Failed to wait for subagent: {}", e)),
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
    use tempfile::tempdir;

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

    #[test]
    fn test_coverage_check_tool() {
        let temp = tempdir().unwrap();
        let lcov_path = temp.path().join("lcov.info");
        std::fs::write(&lcov_path, "LF:100\nLH:80\n").unwrap();

        let result = call_tool(
            "coverage_check",
            &json!({"path": lcov_path.to_str().unwrap()}),
            &temp.path().to_path_buf(),
        );
        assert!(!result["isError"].as_bool().unwrap());
        let content = result["content"][0]["text"].as_str().unwrap();
        assert!(content.contains("\"percentage\": 80.0"));
    }
}
