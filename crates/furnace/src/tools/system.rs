use crate::tools::{tool_error, tool_result};
use forge_core::registry;
use forge_core::sync::SyncTool;
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "facility_sync",
                "description": "Synchronize entire facility registry",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "facility_set_phase",
                "description": "Set the global project phase",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "phase": { "type": "string" }
                    },
                    "required": ["phase"]
                }
            },
            {
                "name": "check_module_health",
                "description": "Provide detailed health and cognitive stats for a Rust file.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "read_pulse_state",
                "description": "Get the transient operational state for a task (context, checkpoints, memory). Use global_id (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" }
                    },
                    "required": ["global_id"]
                }
            },
            {
                "name": "write_pulse_state",
                "description": "Update the transient operational state for a task. Use global_id (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "state": { "type": "object" }
                    },
                    "required": ["global_id", "state"]
                }
            },
            {
                "name": "read_crisis",
                "description": "Read the crisis report for a task. Use global_id (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" }
                    },
                    "required": ["global_id"]
                }
            },
            {
                "name": "write_crisis",
                "description": "Write or update a crisis report for a task. Use global_id (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["global_id", "content"]
                }
            },
            {
                "name": "read_audit_log",
                "description": "Read and filter the facility audit log. Filtering by global_id or caller is recommended.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "requirement_id": { "type": "string" },
                        "caller": { "type": "string" }
                    }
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
        "facility_sync" => {
            let sync_tool = SyncTool::new(project_root);
            match sync_tool.sync() {
                Ok(_) => tool_result("Facility synchronization complete"),
                Err(e) => tool_error(format!("Synchronization failure: {}", e)),
            }
        }
        "facility_set_phase" => {
            // Project phase is now derived from Registry State (Single Truth model).
            // This tool remains for backward compatibility but performs no manual updates.
            tool_result(
                "Project phase is derived automatically from Registry state. Manual override disabled.",
            )
        }
        "check_module_health" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let full_path = project_root.join(path_str);
            if !full_path.exists() {
                return tool_error("File not found");
            }

            let manifest_path = project_root.join("forge/registry/manifest.json");
            let limit = if let Ok(m) = forge_core::registry::read_manifest(&manifest_path) {
                m.config.modularity.max_file_lines
            } else {
                500
            };

            match forge_core::validator::ModularityValidator::check_file_health(&full_path, limit) {
                Ok(report) => tool_result(report),
                Err(e) => tool_error(format!("Modularity analysis failure: {}", e)),
            }
        }
        "read_pulse_state" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            match registry::TaskPulse::read(project_root, global_id) {
                Ok(p) => tool_result(p),
                Err(e) => tool_error(format!("Failed to read pulse state: {}", e)),
            }
        }
        "write_pulse_state" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let mut incoming: registry::TaskPulse =
                match serde_json::from_value(arguments["state"].clone()) {
                    Ok(s) => s,
                    Err(e) => return tool_error(format!("Invalid pulse state format: {}", e)),
                };

            let agent_name =
                std::env::var("FORGE_AGENT_ROLE").unwrap_or_else(|_| "UNKNOWN".to_string());
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();

            // Inject metadata into incoming arrays if missing
            for f in &mut incoming.findings {
                if f.agent.is_empty() {
                    f.agent = agent_name.clone();
                }
                if f.timestamp_secs == 0 {
                    f.timestamp_secs = now;
                }
            }
            for l in &mut incoming.memory {
                if l.agent.is_empty() {
                    l.agent = agent_name.clone();
                }
                if l.timestamp_secs == 0 {
                    l.timestamp_secs = now;
                }
            }
            for c in &mut incoming.checkpoints {
                if c.timestamp_secs == 0 {
                    c.timestamp_secs = now;
                }
            }

            let mut current =
                registry::TaskPulse::read(project_root, global_id).unwrap_or_default();
            current.patch(incoming);

            match current.write(project_root, global_id) {
                Ok(_) => tool_result("Pulse state patched successfully"),
                Err(e) => tool_error(format!("Failed to write pulse state: {}", e)),
            }
        }
        "read_crisis" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let crisis_path = project_root
                .join("forge/.runtime/crisis")
                .join(format!("{}.md", global_id));
            if !crisis_path.exists() {
                return tool_error(format!("Crisis report not found for {}", global_id));
            }
            match std::fs::read_to_string(&crisis_path) {
                Ok(content) => tool_result(content),
                Err(e) => tool_error(format!("Failed to read crisis report: {}", e)),
            }
        }
        "write_crisis" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let Some(content) = arguments["content"].as_str() else {
                return tool_error("Missing required parameter: content");
            };
            let crisis_dir = project_root.join("forge/.runtime/crisis");
            if let Err(e) = std::fs::create_dir_all(&crisis_dir) {
                return tool_error(format!("Failed to create crisis directory: {}", e));
            }
            let crisis_path = crisis_dir.join(format!("{}.md", global_id));
            match std::fs::write(&crisis_path, content) {
                Ok(_) => tool_result("Crisis report updated successfully"),
                Err(e) => tool_error(format!("Failed to write crisis report: {}", e)),
            }
        }
        "read_audit_log" => {
            let global_id = arguments["global_id"].as_str().map(String::from);
            let req_id = arguments["requirement_id"].as_str().map(String::from);
            let caller = arguments["caller"].as_str().map(String::from);

            let filter = forge_core::pure::audit::AuditFilter {
                global_id,
                requirement_id: req_id,
                caller,
            };

            let log_path = project_root.join("forge/.runtime/audit/audit.log");
            if !log_path.exists() {
                return tool_result::<Vec<serde_json::Value>>(vec![]);
            }

            let entries: Vec<serde_json::Value> = std::fs::read_to_string(log_path)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| {
                    serde_json::from_str::<forge_core::pure::audit::AuditEntry>(line).ok()
                })
                .filter(|entry| filter.matches(entry))
                .map(|entry| serde_json::to_value(entry).unwrap())
                .collect();
            tool_result(entries)
        }
        _ => tool_error(format!("Unknown system tool: {}", name)),
    }
}
