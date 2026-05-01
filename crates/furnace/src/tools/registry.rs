use crate::tools::{tool_error, tool_result};
use forge_core::registry;
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "read_manifest",
                "description": "Read the root forge facility manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "read_gates",
                "description": "Read the quality gates configuration (build, test, formatting commands) from the facility manifest without loading the entire project timeline.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "read_specification",
                "description": "Read a semantic Specification document (Markdown) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" }
                    },
                    "required": ["specification_id"]
                }
            },
            {
                "name": "write_specification",
                "description": "Write a semantic Specification document (Markdown) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["specification_id", "content"]
                }
            },
            {
                "name": "read_blueprint",
                "description": "Read a semantic Blueprint design document (Markdown) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "blueprint_id": { "type": "string" }
                    },
                    "required": ["specification_id", "blueprint_id"]
                }
            },
            {
                "name": "write_blueprint",
                "description": "Write a semantic Blueprint design document (Markdown) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "blueprint_id": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["specification_id", "blueprint_id", "content"]
                }
            },
            {
                "name": "read_task",
                "description": "Read a specific task document (Markdown or JSON) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "blueprint_id": { "type": "string" },
                        "task_id": { "type": "string" }
                    },
                    "required": ["specification_id", "blueprint_id", "task_id"]
                }
            },
            {
                "name": "write_task",
                "description": "Write a specific task document (Markdown) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "blueprint_id": { "type": "string" },
                        "task_id": { "type": "string" },
                        "task": { "type": "object" }
                    },
                    "required": ["specification_id", "blueprint_id", "task_id", "task"]
                }
            },
            {
                "name": "patch_manifest",
                "description": "Patch the root forge facility manifest",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "patch": {
                            "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["patch"]
                }
            },
            {
                "name": "patch_task",
                "description": "Patch a specific task document (Markdown or JSON) by ID",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "blueprint_id": { "type": "string" },
                        "task_id": { "type": "string" },
                        "patch": {
                            "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["specification_id", "blueprint_id", "task_id", "patch"]
                }
            },
            {
                "name": "transition_task",
                "description": "Transition a task to a new status",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string" },
                        "blueprint_id": { "type": "string" },
                        "task_id": { "type": "string" },
                        "from_status": { "type": "string" },
                        "to_status": { "type": "string" },
                        "role": { "type": "string" }
                    },
                    "required": ["specification_id", "blueprint_id", "task_id", "from_status", "to_status"]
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
        "read_gates" => {
            let path = project_root.join("forge/registry/manifest.json");

            match registry::read_manifest(&path) {
                Ok(m) => match serde_json::to_value(&m.config.gates) {
                    Ok(val) => tool_result(serde_json::to_string_pretty(&val).unwrap()),
                    Err(e) => tool_error(format!("Error serializing gates: {}", e)),
                },
                Err(e) => tool_error(format!("Error reading manifest: {}", e)),
            }
        }
        "read_manifest" => {
            let path = project_root.join("forge/registry/manifest.json");

            match registry::read_manifest(&path) {
                Ok(m) => {
                    let mut val = serde_json::to_value(&m).unwrap();
                    // Inject computed statuses that are marked as #[serde(skip)]
                    if let Some(specs) =
                        val.get_mut("specifications").and_then(|s| s.as_array_mut())
                    {
                        for (i, spec_entry) in m.specifications.iter().enumerate() {
                            let spec_val = &mut specs[i];
                            spec_val["effective_status"] =
                                serde_json::to_value(spec_entry.computed_status).unwrap();
                            if let Some(blueprints) = spec_val
                                .get_mut("blueprints")
                                .and_then(|b| b.as_array_mut())
                            {
                                for (j, bp_entry) in spec_entry.blueprints.iter().enumerate() {
                                    let bp_val = &mut blueprints[j];
                                    bp_val["effective_status"] =
                                        serde_json::to_value(bp_entry.computed_status).unwrap();
                                    if let Some(tasks) =
                                        bp_val.get_mut("tasks").and_then(|t| t.as_array_mut())
                                    {
                                        for (k, task_entry) in bp_entry.tasks.iter().enumerate() {
                                            tasks[k]["status"] =
                                                serde_json::to_value(task_entry.computed_status)
                                                    .unwrap();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    tool_result(serde_json::to_string_pretty(&val).unwrap())
                }
                Err(e) => tool_error(format!("Error reading manifest: {}", e)),
            }
        }
        "write_manifest" => tool_error("TOOL_REMOVED"),
        "read_specification" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            match registry::read_specification(project_root, spec_id) {
                Ok(content) => tool_result(content),
                Err(e) => tool_error(format!("Error reading spec {}: {}", spec_id, e)),
            }
        }
        "write_specification" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(content) = arguments["content"].as_str() else {
                return tool_error("Missing required parameter: content");
            };
            match registry::write_specification(project_root, spec_id, content) {
                Ok(_) => tool_result(format!("Specification {} updated", spec_id)),
                Err(e) => tool_error(format!("Error writing spec {}: {}", spec_id, e)),
            }
        }
        "read_blueprint" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(bp_id) = arguments["blueprint_id"].as_str() else {
                return tool_error("Missing required parameter: blueprint_id");
            };
            let bp_path = project_root
                .join("forge/registry/specifications")
                .join(spec_id)
                .join("blueprints")
                .join(bp_id)
                .join("blueprint.md");
            match std::fs::read_to_string(&bp_path) {
                Ok(content) => tool_result(content),
                Err(e) => tool_error(format!("Error reading blueprint {}: {}", bp_id, e)),
            }
        }
        "write_blueprint" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(bp_id) = arguments["blueprint_id"].as_str() else {
                return tool_error("Missing required parameter: blueprint_id");
            };
            let Some(content) = arguments["content"].as_str() else {
                return tool_error("Missing required parameter: content");
            };
            match registry::write_blueprint(project_root, spec_id, bp_id, content) {
                Ok(_) => tool_result(format!("Blueprint doc {} updated", bp_id)),
                Err(e) => tool_error(format!("Error writing blueprint doc {}: {}", bp_id, e)),
            }
        }
        "read_task" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(bp_id) = arguments["blueprint_id"].as_str() else {
                return tool_error("Missing required parameter: blueprint_id");
            };
            let Some(task_id) = arguments["task_id"].as_str() else {
                return tool_error("Missing required parameter: task_id");
            };
            let task_dir = project_root
                .join("forge/registry/specifications")
                .join(spec_id)
                .join("blueprints")
                .join(bp_id)
                .join("tasks");
            let path_json = task_dir.join(format!("{}.json", task_id));
            let path_md = task_dir.join(format!("{}.md", task_id));
            let path = if path_md.exists() { path_md } else { path_json };

            match registry::read_task(&path) {
                Ok(t) => {
                    let mut val = serde_json::to_value(&t).unwrap();
                    // Inject runtime fields that are marked as #[serde(skip)]
                    val["status"] = serde_json::to_value(t.status).unwrap();
                    // Inject dependency fields which are now manifest-authoritative but skipped in task file serialization
                    val["depends_on"] = serde_json::to_value(&t.depends_on).unwrap();
                    val["blocks"] = serde_json::to_value(&t.blocks).unwrap();
                    tool_result(serde_json::to_string_pretty(&val).unwrap())
                }
                Err(e) => tool_error(format!("Error reading task {}: {}", task_id, e)),
            }
        }
        "write_task" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(bp_id) = arguments["blueprint_id"].as_str() else {
                return tool_error("Missing required parameter: blueprint_id");
            };
            let Some(task_id) = arguments["task_id"].as_str() else {
                return tool_error("Missing required parameter: task_id");
            };
            let task_dir = project_root
                .join("forge/registry/specifications")
                .join(spec_id)
                .join("blueprints")
                .join(bp_id)
                .join("tasks");
            // write_task always writes Markdown now (T09)
            let path = task_dir.join(format!("{}.md", task_id));

            let task_val = arguments["task"].clone();
            if task_val.get("status").is_some() {
                return tool_error(
                    "STATUS_FIELD_LOCKED: status modification prohibited in write_task. Use transition_task instead.",
                );
            }

            let task: registry::Task = match serde_json::from_value(task_val) {
                Ok(t) => t,
                Err(e) => return tool_error(format!("Invalid task format: {}", e)),
            };
            let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
            match registry::write_task(&path, &task, Some(&global_id)) {
                Ok(_) => {
                    // If a legacy JSON file exists, remove it after successful Markdown write
                    let path_json = task_dir.join(format!("{}.json", task_id));
                    if path_json.exists() {
                        let _ = std::fs::remove_file(path_json);
                    }
                    tool_result(format!("Task {} updated", global_id))
                }
                Err(e) => tool_error(format!("Error writing task {}: {}", global_id, e)),
            }
        }
        "patch_manifest" => {
            let path = project_root.join("forge/registry/manifest.json");
            let patch = arguments["patch"].clone();

            // Status lock check (S0012 2.1, T12)
            let status_locked_msg = "RESTRICTED_PATH: status modification prohibited in patch_manifest. Use transition_task instead.";
            if let Some(obj) = patch.as_object() {
                if obj.contains_key("specifications") {
                    return tool_error(status_locked_msg);
                }
            } else if let Some(arr) = patch.as_array() {
                let is_restricted = arr.iter().any(|op| {
                    op["path"]
                        .as_str()
                        .map(|p| {
                            p.contains("/status")
                                || p.contains("/effective_status")
                                || p.contains("/computed_status")
                                || p.contains("/computed_phase")
                        })
                        .unwrap_or(false)
                });
                if is_restricted {
                    return tool_error(status_locked_msg);
                }
            }

            match registry::patch_manifest(&path, patch) {
                Ok(_) => tool_result("Manifest patched"),
                Err(e) => tool_error(format!("Error patching manifest: {}", e)),
            }
        }
        "patch_task" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(bp_id) = arguments["blueprint_id"].as_str() else {
                return tool_error("Missing required parameter: blueprint_id");
            };
            let Some(task_id) = arguments["task_id"].as_str() else {
                return tool_error("Missing required parameter: task_id");
            };
            let task_dir = project_root
                .join("forge/registry/specifications")
                .join(spec_id)
                .join("blueprints")
                .join(bp_id)
                .join("tasks");
            let path_json = task_dir.join(format!("{}.json", task_id));
            let path_md = task_dir.join(format!("{}.md", task_id));
            let path = if path_md.exists() { path_md } else { path_json };

            let patch = arguments["patch"].clone();

            // Status lock check (S0012 2.1, T03)
            let status_locked_msg = "STATUS_FIELD_LOCKED: status modification prohibited in patch_task. Use transition_task instead.";
            if let Some(obj) = patch.as_object()
                && obj.contains_key("status")
            {
                return tool_error(status_locked_msg);
            } else if let Some(arr) = patch.as_array()
                && arr.iter().any(|op| {
                    op["path"]
                        .as_str()
                        .map(|p| p == "/status" || p.starts_with("/status/"))
                        .unwrap_or(false)
                })
            {
                return tool_error(status_locked_msg);
            }

            let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
            match registry::patch_task(&path, patch, Some(&global_id)) {
                Ok(_) => tool_result(format!("Task {} patched", global_id)),
                Err(e) => tool_error(format!("Error patching task {}: {}", global_id, e)),
            }
        }
        "transition_task" => {
            let Some(spec_id) = arguments["specification_id"].as_str() else {
                return tool_error("Missing required parameter: specification_id");
            };
            let Some(bp_id) = arguments["blueprint_id"].as_str() else {
                return tool_error("Missing required parameter: blueprint_id");
            };
            let Some(task_id) = arguments["task_id"].as_str() else {
                return tool_error("Missing required parameter: task_id");
            };
            let Some(from_status_str) = arguments["from_status"].as_str() else {
                return tool_error("Missing required parameter: from_status");
            };
            let Some(to_status_str) = arguments["to_status"].as_str() else {
                return tool_error("Missing required parameter: to_status");
            };

            let from_status: registry::TaskStatus =
                match serde_json::from_value(serde_json::json!(from_status_str)) {
                    Ok(s) => s,
                    Err(_) => {
                        return tool_error(format!("Invalid from_status: {}", from_status_str));
                    }
                };
            let to_status: registry::TaskStatus =
                match serde_json::from_value(serde_json::json!(to_status_str)) {
                    Ok(s) => s,
                    Err(_) => return tool_error(format!("Invalid to_status: {}", to_status_str)),
                };

            let role: Option<registry::AgentRole> =
                if let Some(role_str) = arguments["role"].as_str() {
                    match serde_json::from_value(serde_json::json!(role_str)) {
                        Ok(r) => Some(r),
                        Err(_) => return tool_error(format!("Invalid role: {}", role_str)),
                    }
                } else {
                    None
                };

            let task_dir = project_root
                .join("forge/registry/specifications")
                .join(spec_id)
                .join("blueprints")
                .join(bp_id)
                .join("tasks");
            let path_json = task_dir.join(format!("{}.json", task_id));
            let path_md = task_dir.join(format!("{}.md", task_id));
            let path = if path_md.exists() { path_md } else { path_json };

            let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
            match registry::transition_task(&path, from_status, to_status, role, Some(&global_id)) {
                Ok(_) => tool_result(format!(
                    "Task {} transitioned from {} to {}",
                    global_id, from_status, to_status
                )),
                Err(e) => tool_error(format!("Error transitioning task {}: {}", global_id, e)),
            }
        }
        _ => tool_error(format!("Unknown registry tool: {}", name)),
    }
}
