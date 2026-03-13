use crate::tools::{tool_error, tool_result};
use forge_core::registry;
use std::path::Path;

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
        _ => tool_error(format!("Unknown registry tool: {}", name)),
    }
}
