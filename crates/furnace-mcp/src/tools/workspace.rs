use crate::tools::{tool_error, tool_result};
use forge_core::workspace::WorkspaceManager;
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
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
            }
        ]
    })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    _role: Option<forge_core::pure::task_machine::role::AgentRole>,
    _scope: Option<String>,
) -> serde_json::Value {
    let manager = WorkspaceManager::new(project_root);

    match name {
        "add_worktree" => {
            let Some(branch) = arguments["branch"].as_str() else {
                return tool_error("Missing required parameter: branch");
            };
            let Some(path) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            match manager.add_worktree(branch, path) {
                Ok(_) => tool_result(format!(
                    "Worktree added for branch {} at path {}",
                    branch, path
                )),
                Err(e) => tool_error(format!("Error adding worktree: {}", e)),
            }
        }
        "remove_worktree" => {
            let Some(path) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            match manager.remove_worktree(path) {
                Ok(_) => tool_result(format!("Worktree at path {} removed", path)),
                Err(e) => tool_error(format!("Error removing worktree: {}", e)),
            }
        }
        "prune_worktree" => {
            let Some(path) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let Some(main_branch) = arguments["mainBranch"].as_str() else {
                return tool_error("Missing required parameter: mainBranch");
            };
            match manager.prune_worktree_safe(path, main_branch) {
                Ok(_) => tool_result(format!("Worktree at path {} pruned safely", path)),
                Err(e) => tool_error(format!("Error pruning worktree: {}", e)),
            }
        }
        "sanitize" => match manager.sanitize() {
            Ok(_) => tool_result("Workspace sanitized"),
            Err(e) => tool_error(format!("Error sanitizing workspace: {}", e)),
        },
        _ => tool_error(format!("Unknown workspace tool: {}", name)),
    }
}
