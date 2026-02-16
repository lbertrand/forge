use forge_core::registry;
use forge_core::workspace::WorkspaceManager;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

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
                Ok(_) => tool_result("Workspace sanitized successfully"),
                Err(e) => tool_error(format!("Error sanitizing workspace: {}", e)),
            }
        }
        "subagent" | "subagent_mock_wait_fail" => {
            let mut instruction = arguments["instruction"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let task_id = arguments["taskId"].as_str();
            let recipe_version = arguments["recipeVersion"].as_str();

            let mut run_dir = project_root.clone();

            if let Some(id) = task_id {
                let workspace_path = project_root.join("forge/workspaces").join(id);

                let mut contract_header =
                    format!("Task: {}\nWorkspace: {}\n", id, workspace_path.display());
                if let Some(version) = recipe_version {
                    contract_header.push_str(&format!("Recipe Version: {}\n", version));
                }
                contract_header.push('\n');

                instruction = format!("{}{}", contract_header, instruction);
                run_dir = workspace_path;
            }

            // Ensure run_dir exists
            if !run_dir.exists() {
                return tool_error(format!(
                    "Workspace directory does not exist: {}",
                    run_dir.display()
                ));
            }

            // Resolve recipe path
            let recipe_name = arguments["recipe"].as_str().unwrap_or_default();
            let recipe_path = project_root
                .join(".goose/recipes")
                .join(format!("{}.yaml", recipe_name));
            let recipe_arg = if recipe_path.exists() {
                recipe_path.to_string_lossy().to_string()
            } else {
                recipe_name.to_string()
            };

            // Execute goose run --recipe <recipe> --no-session --quiet and pipe instruction to stdin
            let child = std::process::Command::new("goose")
                .arg("run")
                .arg("--recipe")
                .arg(recipe_arg)
                .arg("--no-session")
                .arg("--quiet")
                .current_dir(run_dir)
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

                    #[cfg(test)]
                    let output = if name == "subagent_mock_wait_fail" {
                        Err(std::io::Error::other("mock failure"))
                    } else {
                        output
                    };

                    match output {
                        Ok(out) => {
                            if out.status.success() {
                                tool_result(String::from_utf8_lossy(&out.stdout))
                            } else {
                                tool_error(format!(
                                    "Subagent failed: {}",
                                    String::from_utf8_lossy(&out.stderr)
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

            if !full_path.exists() {
                return tool_error(format!("Coverage report not found: {:?}", full_path));
            }

            match std::fs::read_to_string(&full_path) {
                Ok(content) => {
                    let mut total_lines = 0;
                    let mut covered_lines = 0;
                    let mut uncovered_details = Vec::new();
                    let mut current_file = String::new();

                    for line in content.lines() {
                        if let Some(stripped) = line.strip_prefix("SF:") {
                            current_file = stripped.to_string();
                        } else if let Some(stripped) = line.strip_prefix("LF:") {
                            total_lines += stripped.parse::<u64>().unwrap_or(0);
                        } else if let Some(stripped) = line.strip_prefix("LH:") {
                            covered_lines += stripped.parse::<u64>().unwrap_or(0);
                        } else if let Some(stripped) = line.strip_prefix("DA:") {
                            let parts: Vec<&str> = stripped.split(',').collect();
                            if parts.len() == 2 && parts[1] == "0" {
                                uncovered_details.push(format!("{}:{}", current_file, parts[0]));
                            }
                        }
                    }

                    let percentage = if total_lines > 0 {
                        (covered_lines as f64 / total_lines as f64) * 100.0
                    } else {
                        0.0
                    };

                    tool_result(format!(
                        "Coverage: {:.2}%\nTotal Lines: {}\nCovered Lines: {}\nUncovered Lines: {}",
                        percentage,
                        total_lines,
                        covered_lines,
                        uncovered_details.len()
                    ))
                }
                Err(e) => tool_error(format!("Error reading coverage report: {}", e)),
            }
        }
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
    use std::sync::Mutex;
    use tempfile::tempdir;

    static SERIAL_TEST: Mutex<()> = Mutex::new(());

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
        let enum_values = subagent_tool["inputSchema"]["properties"]["recipe"]["enum"]
            .as_array()
            .unwrap();
        assert!(enum_values.iter().any(|v| v.as_str() == Some("foreman")));
        assert!(enum_values.iter().any(|v| v.as_str() == Some("chief")));
    }

    #[test]
    fn test_subagent_tool_includes_task_id_property() {
        let tools = list_tools();
        let tool_list = tools["tools"].as_array().unwrap();
        let subagent_tool = tool_list.iter().find(|t| t["name"] == "subagent").unwrap();
        assert!(
            subagent_tool["inputSchema"]["properties"]
                .get("taskId")
                .is_some()
        );
    }

    #[test]
    fn test_subagent_tool_injects_task_id_and_path() {
        let _guard = SERIAL_TEST.lock().unwrap();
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

        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let args = json!({
            "recipe": "smith",
            "instruction": "fix this bug",
            "taskId": "B0001-T17",
            "recipeVersion": "1.2.3"
        });

        // We need a dummy recipe for goose to start (even if it's a mock)
        let workspace_dir = project_root.join("forge/workspaces/B0001-T17");
        std::fs::create_dir_all(&workspace_dir).unwrap();
        let recipe_dir = workspace_dir.join(".goose").join("recipes");
        std::fs::create_dir_all(&recipe_dir).unwrap();
        std::fs::write(recipe_dir.join("smith.yaml"), "title: smith").unwrap();

        let result = call_tool("subagent", &args, &project_root);
        if result["isError"].as_bool().unwrap_or(false) {
            panic!(
                "Subagent tool returned error: {}",
                result["content"][0]["text"]
            );
        }

        let input_captured = std::fs::read_to_string(workspace_dir.join("subagent_input.txt"))
            .expect("Failed to read subagent_input.txt");
        assert!(input_captured.contains("Task: B0001-T17"));
        assert!(input_captured.contains("Workspace:"));
        assert!(input_captured.contains("Recipe Version: 1.2.3"));
        assert!(input_captured.contains("fix this bug"));

        // Restore PATH
        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    fn setup_mock_goose(project_root: &Path) {
        use std::ffi::OsString;
        // Create a mock goose binary
        let bin_dir = project_root.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Write a script that just echoes "Success" and exits
            std::fs::write(&goose_path, "#!/bin/sh\necho Success\nexit 0").unwrap();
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

        // This is safe-ish because we are in a single-threaded test runner or we don't care about other tests' PATH
        // But in reality, PATH is global.
        unsafe {
            std::env::set_var("PATH", new_path);
        }
    }

    #[test]
    fn test_call_subagent_tool() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        setup_mock_goose(&project_root);

        // Create a mock recipe in the temp dir
        let recipe_dir = project_root.join(".goose").join("recipes");
        std::fs::create_dir_all(&recipe_dir).unwrap();
        let recipe_path = recipe_dir.join("smith.yaml");
        std::fs::write(
            recipe_path,
            "title: Smith\ndescription: test\nprompt: test\ninstructions: test",
        )
        .unwrap();

        let args = json!({
            "recipe": "smith",
            "instruction": "echo 'hello'",
            "taskId": "B0001-T01"
        });
        // Create workspace dir and recipe
        let workspace_dir = project_root.join("forge/workspaces/B0001-T01");
        std::fs::create_dir_all(workspace_dir.join(".goose/recipes")).unwrap();
        let recipe_path = workspace_dir.join(".goose/recipes/smith.yaml");
        std::fs::write(
            recipe_path,
            "title: Smith\ndescription: test\nprompt: test\ninstructions: test",
        )
        .unwrap();

        let result = call_tool("subagent", &args, &project_root);

        if result["isError"].as_bool().unwrap_or(false) {
            panic!(
                "Subagent tool returned error: {}",
                result["content"][0]["text"]
            );
        }
    }

    #[test]
    fn test_subagent_tool_fails_on_invalid_recipe() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        // Even with mock goose, it should fail if goose itself returns non-zero (which we'll mock)

        // Create a mock goose binary that fails
        let bin_dir = project_root.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&goose_path, "#!/bin/sh\necho 'Error' >&2\nexit 1").unwrap();
            let mut perms = std::fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&goose_path, perms).unwrap();
        }
        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let args = json!({
            "recipe": "nonexistent",
            "instruction": "echo 'hello'",
            "taskId": "B0001-T01"
        });
        // Create workspace dir
        std::fs::create_dir_all(project_root.join("forge/workspaces/B0001-T01")).unwrap();

        let result = call_tool("subagent", &args, &project_root);

        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Subagent failed")
        );

        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[test]
    fn test_registry_tools() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let forge_dir = project_root.join("forge");
        std::fs::create_dir_all(&forge_dir).unwrap();
        let manifest_path = forge_dir.join("manifest.json");

        // Test write_manifest
        let manifest = json!({
            "project": "test",
            "version": "0.1.0",
            "status": "PLANNING",
            "specifications": []
        });
        let args = json!({
            "path": manifest_path.to_str().unwrap(),
            "manifest": manifest
        });
        let result = call_tool("write_manifest", &args, &project_root);
        assert!(!result["isError"].as_bool().unwrap_or(false));

        // Test read_manifest
        let args = json!({
            "path": manifest_path.to_str().unwrap()
        });
        let result = call_tool("read_manifest", &args, &project_root);
        assert!(!result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("test")
        );

        // Test blueprint tools
        let blueprint_path = forge_dir.join("blueprint.json");
        let blueprint = json!({
            "id": "B0001",
            "title": "Test Blueprint",
            "specification": "S0001",
            "status": "APPROVED"
        });
        let result = call_tool(
            "write_blueprint",
            &json!({"path": blueprint_path.to_str().unwrap(), "blueprint": blueprint}),
            &project_root,
        );
        assert!(!result["isError"].as_bool().unwrap_or(false));

        let result = call_tool(
            "read_blueprint",
            &json!({"path": blueprint_path.to_str().unwrap()}),
            &project_root,
        );
        assert!(!result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("B0001")
        );

        // Test task tools
        let task_path = forge_dir.join("task.json");
        let task = json!({
            "id": "T01",
            "blueprint": "B0001",
            "title": "Test Task",
            "status": "PENDING",
            "depends_on": [],
            "blocks": [],
            "ears_requirements": []
        });
        let result = call_tool(
            "write_task",
            &json!({"path": task_path.to_str().unwrap(), "task": task}),
            &project_root,
        );
        assert!(!result["isError"].as_bool().unwrap_or(false));

        let result = call_tool(
            "read_task",
            &json!({"path": task_path.to_str().unwrap()}),
            &project_root,
        );
        assert!(!result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("T01")
        );
    }

    #[test]
    fn test_workspace_tools() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();

        // Mocking git is hard, but we can test sanitize which just needs some files
        std::fs::create_dir_all(project_root.join("forge")).unwrap();
        std::fs::write(project_root.join("untracked.txt"), "hello").unwrap();

        let result = call_tool("sanitize", &json!({}), &project_root);
        // It might fail because it's not a git repo, but it should still hit the code path
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error sanitizing")
        );
    }

    #[test]
    fn test_registry_tools_errors() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let non_existent = project_root.join("non_existent.json");

        // read_manifest error
        let result = call_tool(
            "read_manifest",
            &json!({"path": non_existent.to_str().unwrap()}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading manifest")
        );

        // write_manifest invalid format
        let result = call_tool(
            "write_manifest",
            &json!({"path": "test.json", "manifest": {"invalid": "format"}}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Invalid manifest format")
        );

        // read_blueprint error
        let result = call_tool(
            "read_blueprint",
            &json!({"path": non_existent.to_str().unwrap()}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading blueprint")
        );

        // write_blueprint invalid format
        let result = call_tool(
            "write_blueprint",
            &json!({"path": "test.json", "blueprint": {"invalid": "format"}}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Invalid blueprint format")
        );

        // read_task error
        let result = call_tool(
            "read_task",
            &json!({"path": non_existent.to_str().unwrap()}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error reading task")
        );

        // write_task invalid format
        let result = call_tool(
            "write_task",
            &json!({"path": "test.json", "task": {"invalid": "format"}}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Invalid task format")
        );
    }

    #[test]
    fn test_workspace_tools_errors() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();

        // add_worktree error
        let result = call_tool(
            "add_worktree",
            &json!({"branch": "main", "path": "wt"}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error adding worktree")
        );

        // remove_worktree error
        let result = call_tool("remove_worktree", &json!({"path": "wt"}), &project_root);
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error removing worktree")
        );
    }

    #[test]
    fn test_subagent_tool_errors() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();

        // Workspace directory does not exist
        let args = json!({
            "recipe": "smith",
            "instruction": "test",
            "taskId": "NONEXISTENT"
        });
        let result = call_tool("subagent", &args, &project_root);
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Workspace directory does not exist")
        );

        // Failed to spawn subagent (goose not in path)
        let args = json!({
            "recipe": "smith",
            "instruction": "test",
            "taskId": "B0001-T01"
        });
        let workspace_dir = project_root.join("forge/workspaces/B0001-T01");
        std::fs::create_dir_all(&workspace_dir).unwrap();

        // Temporarily clear PATH to make goose fail to spawn
        let old_path = std::env::var_os("PATH").unwrap();
        unsafe {
            std::env::set_var("PATH", "");
        }

        let result = call_tool("subagent", &args, &project_root);

        // Restore PATH
        unsafe {
            std::env::set_var("PATH", old_path);
        }

        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Failed to spawn subagent")
        );
    }

    #[test]
    fn test_unknown_tool() {
        let temp = tempdir().unwrap();
        let result = call_tool("unknown", &json!({}), &temp.path().to_path_buf());
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Unknown tool")
        );
    }

    #[test]
    fn test_subagent_wait_error() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();

        // Setup mock goose that fails
        let bin_dir = project_root.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let goose_path = bin_dir.join("goose");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&goose_path, "#!/bin/sh\nexit 1").unwrap();
            let mut perms = std::fs::metadata(&goose_path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&goose_path, perms).unwrap();
        }
        let old_path = std::env::var_os("PATH").unwrap();
        let mut new_path = std::ffi::OsString::from(&bin_dir);
        new_path.push(":");
        new_path.push(&old_path);
        unsafe {
            std::env::set_var("PATH", new_path);
        }

        let workspace_dir = project_root.join("forge/workspaces/B1");
        std::fs::create_dir_all(&workspace_dir).unwrap();

        // This hits the Ok(out) with success=false branch
        let result = call_tool(
            "subagent",
            &json!({
                "recipe": "smith",
                "instruction": "false",
                "taskId": "B1"
            }),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));

        // Restore PATH
        unsafe {
            std::env::set_var("PATH", old_path);
        }
    }

    #[test]
    fn test_subagent_wait_error_mock() {
        let _guard = SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let workspace_dir = project_root.join("forge/workspaces/B1");
        std::fs::create_dir_all(&workspace_dir).unwrap();

        // This hits the Err(e) branch of wait_with_output via mock
        let result = call_tool(
            "subagent_mock_wait_fail",
            &json!({
                "recipe": "smith",
                "instruction": "test",
                "taskId": "B1"
            }),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Failed to wait for subagent")
        );
    }

    #[test]
    fn test_workspace_tools_success() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();

        // Initialize a real git repo
        std::process::Command::new("git")
            .arg("init")
            .current_dir(&project_root)
            .output()
            .unwrap();

        // Need at least one commit for some git operations
        std::process::Command::new("git")
            .arg("commit")
            .arg("--allow-empty")
            .arg("-m")
            .arg("initial commit")
            .current_dir(&project_root)
            .output()
            .unwrap();

        // add_worktree success
        let wt_path = project_root.join("wt1");
        let result = call_tool(
            "add_worktree",
            &json!({"branch": "test-branch", "path": wt_path.to_str().unwrap()}),
            &project_root,
        );
        if result["isError"].as_bool().unwrap_or(false) {
            panic!("add_worktree failed: {}", result["content"][0]["text"]);
        }
        assert!(!result["isError"].as_bool().unwrap_or(false));

        // remove_worktree success
        let result = call_tool(
            "remove_worktree",
            &json!({"path": wt_path.to_str().unwrap()}),
            &project_root,
        );
        assert!(!result["isError"].as_bool().unwrap_or(false));

        // sanitize success
        let result = call_tool("sanitize", &json!({}), &project_root);
        assert!(!result["isError"].as_bool().unwrap_or(false));

        // prune_worktree success (need to setup branch and merge)
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(["checkout", "-b", "feature-p"])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(["commit", "--allow-empty", "-m", "feature commit"])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(["checkout", "main"])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(["merge", "feature-p"])
            .output()
            .unwrap();

        let wt_path_p = project_root.join("wt-p");
        // We need to add the worktree first so it can be pruned
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args([
                "worktree",
                "add",
                "-b",
                "feature-p-wt",
                wt_path_p.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        let result = call_tool(
            "prune_worktree",
            &json!({"path": wt_path_p.to_str().unwrap(), "mainBranch": "main"}),
            &project_root,
        );
        if result["isError"].as_bool().unwrap_or(false) {
            panic!("prune_worktree failed: {}", result["content"][0]["text"]);
        }
        assert!(!result["isError"].as_bool().unwrap_or(false));
    }

    #[test]
    fn test_tool_errors_io() {
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();

        let manifest_path = project_root.join("manifest.json");
        std::fs::write(&manifest_path, "{}").unwrap();

        // Make file read-only
        let mut perms = std::fs::metadata(&manifest_path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&manifest_path, perms).unwrap();

        // write_manifest error (permission denied)
        let manifest = json!({
            "project": "test",
            "version": "0.1.0",
            "status": "PLANNING",
            "specifications": []
        });
        let result = call_tool(
            "write_manifest",
            &json!({"path": manifest_path.to_str().unwrap(), "manifest": manifest}),
            &project_root,
        );

        // Restore permissions
        let mut perms = std::fs::metadata(&manifest_path).unwrap().permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            perms.set_mode(0o644);
        }
        #[cfg(not(unix))]
        perms.set_readonly(false);
        std::fs::set_permissions(&manifest_path, perms).unwrap();

        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error writing manifest")
        );

        // blueprint and task tools errors
        let blueprint_path = project_root.join("blueprint.json");
        std::fs::write(&blueprint_path, "{}").unwrap();
        let mut perms = std::fs::metadata(&blueprint_path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&blueprint_path, perms).unwrap();

        let result = call_tool(
            "write_blueprint",
            &json!({"path": blueprint_path.to_str().unwrap(), "blueprint": {"id": "B", "title": "T", "specification": "S", "status": "APPROVED"}}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error writing blueprint")
        );

        let task_path = project_root.join("task.json");
        std::fs::write(&task_path, "{}").unwrap();
        let mut perms = std::fs::metadata(&task_path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&task_path, perms).unwrap();

        let result = call_tool(
            "write_task",
            &json!({"path": task_path.to_str().unwrap(), "task": {"id": "T", "blueprint": "B", "title": "T", "status": "PENDING", "depends_on": [], "blocks": [], "ears_requirements": []}}),
            &project_root,
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Error writing task")
        );
    }

    #[test]
    fn test_coverage_check_tool() {
        let temp = tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let lcov_path = root.join("lcov.info");

        let lcov_content = "SF:file1.rs\nLF:10\nLH:8\nDA:1,1\nDA:2,0\nend_of_record\n";
        std::fs::write(&lcov_path, lcov_content).unwrap();

        let result = call_tool("coverage_check", &json!({"path": "lcov.info"}), &root);
        assert!(!result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Coverage: 80.00%")
        );
    }

    #[test]
    fn test_coverage_check_missing_file() {
        let temp = tempdir().unwrap();
        let result = call_tool(
            "coverage_check",
            &json!({"path": "nonexistent.info"}),
            &temp.path().to_path_buf(),
        );
        assert!(result["isError"].as_bool().unwrap_or(false));
    }

    #[test]
    fn test_coverage_check_malformed_lcov() {
        let temp = tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let lcov_path = root.join("bad.info");
        std::fs::write(&lcov_path, "NOT LCOV").unwrap();

        let result = call_tool("coverage_check", &json!({"path": "bad.info"}), &root);
        assert!(!result["isError"].as_bool().unwrap_or(false));
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Coverage: 0.00%")
        );
    }

    #[cfg(test)]
    mod coverage_tool_tests {
        use super::*;

        #[test]
        fn test_list_tools_includes_coverage_check() {
            let tools = list_tools();
            let tool_list = tools["tools"].as_array().unwrap();
            assert!(tool_list.iter().any(|t| t["name"] == "coverage_check"));
        }

        #[test]
        fn test_coverage_check_zero_total_lines() {
            let temp = tempdir().unwrap();
            let root = temp.path().to_path_buf();
            let lcov_path = root.join("zero.info");
            std::fs::write(&lcov_path, "SF:test.rs\nLF:0\nLH:0\nend_of_record\n").unwrap();

            let result = call_tool("coverage_check", &json!({"path": "zero.info"}), &root);
            assert!(!result["isError"].as_bool().unwrap_or(false));
            assert!(
                result["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("Coverage: 0.00%")
            );
        }

        #[test]
        fn test_coverage_check_absolute_path() {
            let temp = tempdir().unwrap();
            let root = temp.path().to_path_buf();
            let lcov_path = root.join("abs.info");
            std::fs::write(&lcov_path, "SF:test.rs\nLF:10\nLH:10\nend_of_record\n").unwrap();

            let result = call_tool(
                "coverage_check",
                &json!({"path": lcov_path.to_str().unwrap()}),
                &root,
            );
            assert!(!result["isError"].as_bool().unwrap_or(false));
            assert!(
                result["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("Coverage: 100.00%")
            );
        }

        #[test]
        fn test_coverage_check_read_error() {
            let temp = tempdir().unwrap();
            let root = temp.path().to_path_buf();
            let lcov_path = root.join("unreadable.info");
            std::fs::write(&lcov_path, "test").unwrap();

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&lcov_path).unwrap().permissions();
                perms.set_mode(0o000);
                std::fs::set_permissions(&lcov_path, perms).unwrap();

                let result =
                    call_tool("coverage_check", &json!({"path": "unreadable.info"}), &root);
                assert!(result["isError"].as_bool().unwrap_or(false));
                assert!(
                    result["content"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains("Error reading coverage report")
                );

                // Reset permissions so tempdir can cleanup
                let mut perms = std::fs::metadata(&lcov_path).unwrap().permissions();
                perms.set_mode(0o644);
                std::fs::set_permissions(&lcov_path, perms).unwrap();
            }
        }
    }
}
