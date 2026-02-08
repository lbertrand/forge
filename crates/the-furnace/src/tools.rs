use serde_json::{json, Value};
use std::path::Path;
use forge_core::registry;

pub fn list_tools() -> Value {
    json!({
        "tools": [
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
            }
        ]
    })
}

pub fn call_tool(name: &str, arguments: &Value) -> Value {
    match name {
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
