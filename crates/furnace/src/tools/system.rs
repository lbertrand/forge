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
                "name": "patch_pulse_state",
                "description": "Perform a granular partial update (Patch) on the pulse state",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "patch": { "type": "object" }
                    },
                    "required": ["global_id", "patch"]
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
                "description": "Write a full crisis report for a task.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "crisis": { "type": "object" }
                    },
                    "required": ["global_id", "crisis"]
                }
            },
            {
                "name": "patch_crisis",
                "description": "Perform a granular partial update (Patch) on the crisis report",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "patch": { "type": "object" }
                    },
                    "required": ["global_id", "patch"]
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
        "patch_pulse_state" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let patch: std::collections::HashMap<String, serde_json::Value> =
                match serde_json::from_value(arguments["patch"].clone()) {
                    Ok(p) => p,
                    Err(e) => return tool_error(format!("Invalid patch format: {}", e)),
                };

            match registry::TaskPulse::write_patch(project_root, global_id, patch) {
                Ok(_) => tool_result("Pulse state patched successfully"),
                Err(e) => tool_error(format!("Failed to patch pulse state: {}", e)),
            }
        }
        "read_crisis" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            match registry::read_crisis(project_root, global_id) {
                Ok(c) => tool_result(c),
                Err(e) => tool_error(format!("Failed to read crisis report: {}", e)),
            }
        }
        "write_crisis" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let crisis: registry::Crisis = match serde_json::from_value(arguments["crisis"].clone())
            {
                Ok(c) => c,
                Err(e) => return tool_error(format!("Invalid crisis format: {}", e)),
            };

            if global_id != crisis.global_id {
                return tool_error(format!(
                    "global_id mismatch: {} vs {}",
                    global_id, crisis.global_id
                ));
            }

            match registry::write_crisis(project_root, &crisis) {
                Ok(_) => tool_result("Crisis report updated successfully"),
                Err(e) => tool_error(format!("Failed to write crisis report: {}", e)),
            }
        }
        "patch_crisis" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let patch: std::collections::HashMap<String, serde_json::Value> =
                match serde_json::from_value(arguments["patch"].clone()) {
                    Ok(p) => p,
                    Err(e) => return tool_error(format!("Invalid patch format: {}", e)),
                };

            match registry::patch_crisis(project_root, global_id, patch) {
                Ok(_) => tool_result("Crisis report patched successfully"),
                Err(e) => tool_error(format!("Failed to patch crisis report: {}", e)),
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
