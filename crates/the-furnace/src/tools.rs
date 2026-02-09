use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use forge_core::registry;
use forge_core::workspace::WorkspaceManager;

pub fn list_tools() -> Value {
    json!({
        "tools": [
            // Registry Tools (from T14)
            {
                "name": "read_manifest",
                "description": "Read the registry manifest",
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
                "description": "Write the registry manifest",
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
            // Workspace Tools (from T15)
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
                            "enum": ["analyst", "planner", "smith", "foreman", "auditor", "inspector"]
                        },
                        "instruction": { "type": "string" },
                        "taskId": { "type": "string" }
                    },
                    "required": ["recipe", "instruction", "taskId"]
                }
            }
        ]
    })
}

pub fn call_tool(name: &str, arguments: &Value, project_root: &PathBuf) -> Value {
    match name {
        // Registry Tools
        "read_manifest" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match registry::read_manifest(path) {
                Ok(m) => tool_result(serde_json::to_string_pretty(&m).unwrap()),
                Err(e) => tool_error(format!("Error reading manifest: {}", e)),
            }
        },
        "write_manifest" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Manifest>(arguments["manifest"].clone()) {
                Ok(m) => match registry::write_manifest(path, &m) {
                    Ok(_) => tool_result("Manifest written successfully"),
                    Err(e) => tool_error(format!("Error writing manifest: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid manifest format: {}", e)),
            }
        },
        "read_blueprint" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match registry::read_blueprint(path) {
                Ok(b) => tool_result(serde_json::to_string_pretty(&b).unwrap()),
                Err(e) => tool_error(format!("Error reading blueprint: {}", e)),
            }
        },
        "write_blueprint" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Blueprint>(arguments["blueprint"].clone()) {
                Ok(b) => match registry::write_blueprint(path, &b) {
                    Ok(_) => tool_result("Blueprint written successfully"),
                    Err(e) => tool_error(format!("Error writing blueprint: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid blueprint format: {}", e)),
            }
        },
        "read_task" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match registry::read_task(path) {
                Ok(t) => tool_result(serde_json::to_string_pretty(&t).unwrap()),
                Err(e) => tool_error(format!("Error reading task: {}", e)),
            }
        },
        "write_task" => {
            let path = Path::new(arguments["path"].as_str().unwrap_or_default());
            match serde_json::from_value::<registry::Task>(arguments["task"].clone()) {
                Ok(t) => match registry::write_task(path, &t) {
                    Ok(_) => tool_result("Task written successfully"),
                    Err(e) => tool_error(format!("Error writing task: {}", e)),
                },
                Err(e) => tool_error(format!("Invalid task format: {}", e)),
            }
        },
        // Workspace Tools
        "add_worktree" => {
            let branch = arguments["branch"].as_str().unwrap_or_default();
            let path = arguments["path"].as_str().unwrap_or_default();
            let manager = WorkspaceManager::new(project_root);
            match manager.add_worktree(branch, path) {
                Ok(_) => tool_result(format!("Worktree added for branch {} at path {}", branch, path)),
                Err(e) => tool_error(format!("Error adding worktree: {}", e)),
            }
        },
        "remove_worktree" => {
            let path = arguments["path"].as_str().unwrap_or_default();
            let manager = WorkspaceManager::new(project_root);
            match manager.remove_worktree(path) {
                Ok(_) => tool_result(format!("Worktree at path {} removed", path)),
                Err(e) => tool_error(format!("Error removing worktree: {}", e)),
            }
        },
        "sanitize" => {
            let manager = WorkspaceManager::new(project_root);
            match manager.sanitize() {
                Ok(_) => tool_result("Workspace sanitized successfully"),
                Err(e) => tool_error(format!("Error sanitizing workspace: {}", e)),
            }
        },
        "subagent" => {
            let recipe = arguments["recipe"].as_str().unwrap_or_default();
            let mut instruction = arguments["instruction"].as_str().unwrap_or_default().to_string();
            let task_id = arguments["taskId"].as_str();

            if let Some(id) = task_id {
                let workspace_path = project_root.join("forge/workspaces").join(id);
                instruction = format!(
                    "Task: {}\nWorkspace: {}\n\n{}",
                    id,
                    workspace_path.display(),
                    instruction
                );
            }
            
            // Execute goose run --recipe <recipe> --no-session --quiet and pipe instruction to stdin
            let child = std::process::Command::new("goose")
                .arg("run")
                .arg("--recipe")
                .arg(recipe)
                .arg("--no-session")
                .arg("--quiet")
                .current_dir(project_root)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn();

            match child {
                Ok(mut child) => {
                    if let Some(mut stdin) = child.stdin.take() {
                        use std::io::Write;
                        stdin.write_all(instruction.as_bytes()).ok();
                    }

                    let output = child.wait_with_output();

                    match output {
                        Ok(out) => {
                            if out.status.success() {
                                tool_result(String::from_utf8_lossy(&out.stdout))
                            } else {
                                tool_error(format!("Subagent failed: {}", String::from_utf8_lossy(&out.stderr)))
                            }
                        }
                        Err(e) => tool_error(format!("Failed to wait for subagent: {}", e)),
                    }
                }
                Err(e) => tool_error(format!("Failed to spawn subagent: {}", e)),
            }
        },
        _ => tool_error(format!("Unknown tool: {}", name)),
    }
}

fn tool_result<S: Into<String>>(text: S) -> Value {
    json!({
        "content": [
            {
                "type": "text",
                "text": text.into()
            }
        ]
    })
}

fn tool_error<S: Into<String>>(message: S) -> Value {
    json!({
        "isError": true,
        "content": [
            {
                "type": "text",
                "text": message.into()
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_list_tools_includes_subagent() {
        let tools = list_tools();
        let tool_list = tools["tools"].as_array().unwrap();
        assert!(tool_list.iter().any(|t| t["name"] == "subagent"));
    }

    #[test]
    fn test_subagent_tool_includes_foreman_recipe() {
        let tools = list_tools();
        let tool_list = tools["tools"].as_array().unwrap();
        let subagent_tool = tool_list.iter().find(|t| t["name"] == "subagent").unwrap();
        let enum_values = subagent_tool["inputSchema"]["properties"]["recipe"]["enum"].as_array().unwrap();
        assert!(enum_values.iter().any(|v| v.as_str() == Some("foreman")));
    }

    #[test]
    fn test_subagent_tool_includes_task_id_property() {
        let tools = list_tools();
        let tool_list = tools["tools"].as_array().unwrap();
        let subagent_tool = tool_list.iter().find(|t| t["name"] == "subagent").unwrap();
        assert!(subagent_tool["inputSchema"]["properties"].get("taskId").is_some());
    }

    #[test]
    fn test_subagent_tool_injects_task_id_and_path() {
        use std::ffi::OsString;
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        
        // Create a mock goose binary
        let bin_dir = project_root.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Write a script that reads stdin and writes it to a file
            std::fs::write(&goose_path, "#!/bin/sh\ncat - > subagent_input.txt").unwrap();
            let mut perms = std::fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&goose_path, perms).unwrap();
        }

        // Update PATH to include bin_dir
        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = OsString::from(&bin_dir);
        #[cfg(unix)]
        new_path.push(":");
        #[cfg(windows)]
        new_path.push(";");
        new_path.push(&old_path);
        
        unsafe { std::env::set_var("PATH", new_path); }

        let args = json!({
            "recipe": "smith",
            "instruction": "fix this bug",
            "taskId": "B0001-T17"
        });
        
        // We need a dummy recipe for goose to start (even if it's a mock)
        let recipe_dir = project_root.join(".goose").join("recipes");
        std::fs::create_dir_all(&recipe_dir).unwrap();
        std::fs::write(recipe_dir.join("smith.yaml"), "title: smith").unwrap();

        let result = call_tool("subagent", &args, &project_root);
        if result["isError"].as_bool().unwrap_or(false) {
            panic!("Subagent tool returned error: {}", result["content"][0]["text"]);
        }
        
        let input_captured = std::fs::read_to_string(project_root.join("subagent_input.txt")).expect("Failed to read subagent_input.txt");
        assert!(input_captured.contains("Task: B0001-T17"));
        assert!(input_captured.contains("Workspace:"));
        assert!(input_captured.contains("fix this bug"));

        // Restore PATH
        unsafe { std::env::set_var("PATH", old_path); }
    }

    #[test]
    fn test_call_subagent_tool() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        
        // Create a mock recipe in the temp dir
        let recipe_dir = project_root.join(".goose").join("recipes");
        std::fs::create_dir_all(&recipe_dir).unwrap();
        let recipe_path = recipe_dir.join("smith.yaml");
        std::fs::write(recipe_path, "title: Smith\ndescription: test\nprompt: test\ninstructions: test").unwrap();

        let args = json!({
            "recipe": "smith",
            "instruction": "echo 'hello'",
            "taskId": "B0001-T01"
        });
        let result = call_tool("subagent", &args, &project_root);
        
        if result["isError"].as_bool().unwrap_or(false) {
            panic!("Subagent tool returned error: {}", result["content"][0]["text"]);
        }
    }
}