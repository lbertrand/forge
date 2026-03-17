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
                "description": "Get the transient operational state for a task (context, checkpoints, memory).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "taskId": { "type": "string" }
                    },
                    "required": ["taskId"]
                }
            },
            {
                "name": "write_pulse_state",
                "description": "Update the transient operational state for a task.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "taskId": { "type": "string" },
                        "state": { "type": "object" }
                    },
                    "required": ["taskId", "state"]
                }
            },
            {
                "name": "read_audit_log",
                "description": "Read and filter the facility audit log.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "taskId": { "type": "string" },
                        "requirementId": { "type": "string" }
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
            let phase_str = arguments["phase"].as_str().unwrap_or_default();
            let phase = match serde_json::from_value(serde_json::json!(phase_str)) {
                Ok(p) => p,
                Err(_) => return tool_error(format!("Invalid phase: {}", phase_str)),
            };

            let manifest_path = project_root.join("forge/registry/manifest.json");
            match registry::read_manifest(&manifest_path) {
                Ok(mut manifest) => {
                    manifest.status = phase;
                    match registry::write_manifest(&manifest_path, &manifest) {
                        Ok(_) => tool_result(format!("Project phase updated to {:?}", phase)),
                        Err(e) => tool_error(format!("Failed to write manifest: {}", e)),
                    }
                }
                Err(e) => tool_error(format!("Failed to read manifest: {}", e)),
            }
        }
        "check_module_health" => {
            let path_str = arguments["path"].as_str().unwrap_or_default();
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
            let task_id = arguments["taskId"].as_str().unwrap_or_default();
            match registry::TaskPulse::read(project_root, task_id) {
                Ok(p) => tool_result(p),
                Err(e) => tool_error(format!("Failed to read pulse state: {}", e)),
            }
        }
        "write_pulse_state" => {
            let task_id = arguments["taskId"].as_str().unwrap_or_default();
            let state: registry::TaskPulse =
                match serde_json::from_value(arguments["state"].clone()) {
                    Ok(s) => s,
                    Err(e) => return tool_error(format!("Invalid pulse state format: {}", e)),
                };
            match state.write(project_root, task_id) {
                Ok(_) => tool_result("Pulse state updated"),
                Err(e) => tool_error(format!("Failed to write pulse state: {}", e)),
            }
        }
        "read_audit_log" => {
            let task_id = arguments["taskId"].as_str().map(String::from);
            let req_id = arguments["requirementId"].as_str().map(String::from);

            let filter = forge_core::pure::audit::AuditFilter {
                task_id,
                requirement_id: req_id,
            };

            let log_path = project_root.join("forge/.runtime/audit/audit.log");
            if !log_path.exists() {
                return tool_result::<Vec<serde_json::Value>>(vec![]);
            }

            use std::io::{BufRead, BufReader};
            let file = match std::fs::File::open(&log_path) {
                Ok(f) => f,
                Err(e) => return tool_error(format!("Failed to open audit log: {}", e)),
            };

            let reader = BufReader::new(file);
            let entries: Vec<_> = reader
                .lines()
                .map_while(Result::ok)
                .filter_map(|line| {
                    serde_json::from_str::<forge_core::pure::audit::AuditEntry>(&line).ok()
                })
                .filter(|entry| filter.matches(entry))
                .collect();
            tool_result(entries)
        }
        _ => tool_error(format!("Unknown system tool: {}", name)),
    }
}
