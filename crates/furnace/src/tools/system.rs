use crate::tools::{tool_error, tool_result};
use forge_core::registry;
use forge_core::sync::SyncTool;
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "sync_facility",
                "description": "Synchronize entire facility registry",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "set_facility_phase",
                "description": "Set the global project phase",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "phase": { "enum": ["BOOTSTRAPPING", "VISION", "PLANNING", "IMPLEMENTATION", "REVIEW", "STABILIZATION", "IDLE"] }
                    },
                    "required": ["phase"]
                }
            },
            {
                "name": "verify_module_health",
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
                "name": "read_pulse",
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
                "name": "write_pulse",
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
                "name": "patch_pulse",
                "description": "Perform a granular partial update (Patch) on the pulse state",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "patch": {
                            "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
                    },
                    "required": ["global_id", "patch"]
                }
            },
            {
                "name": "transition_pulse_phase",
                "description": "Transition the task pulse to a new high-level phase (e.g., IMPLEMENTATION -> INSPECTION_PENDING).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "from_phase": { "enum": ["IDLE", "IMPLEMENTATION", "INSPECTION_PENDING", "INSPECTION", "AUDIT_PENDING", "AUDIT", "REVIEW_PENDING", "REVIEW", "REWORK_REQUIRED", "PROPOSED"] },
                        "to_phase": { "enum": ["IDLE", "IMPLEMENTATION", "INSPECTION_PENDING", "INSPECTION", "AUDIT_PENDING", "AUDIT", "REVIEW_PENDING", "REVIEW", "REWORK_REQUIRED", "PROPOSED"] }
                    },
                    "required": ["global_id", "from_phase", "to_phase"]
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
                        "patch": {
                            "anyOf": [
                                { "type": "object" },
                                { "type": "array" }
                            ]
                        }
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
                        "caller": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR"] }
                    }
                }
            },
            {
                "name": "read_findings",
                "description": "Read the findings log for a task. Use global_id (e.g., S0001-B001-T01).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" }
                    },
                    "required": ["global_id"]
                }
            },
            {
                "name": "append_finding",
                "description": "Atomically append a finding to the task's findings.log. Type: VERDICT|CHECKPOINT|LESSON|STATE_CHANGE.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "agent": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR"] },
                        "type": { "enum": ["VERDICT", "CHECKPOINT", "LESSON", "STATE_CHANGE"] },
                        "verdict": { "enum": ["PASS", "FAIL", "REWORK"] },
                        "details": { "type": "string" },
                        "data": { "type": "object" }
                    },
                    "required": ["global_id", "type", "details"]
                }
            },
            {
                "name": "append_audit",
                "description": "Atomically append a custom audit entry to the task's audit.log.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "global_id": { "type": "string" },
                        "agent": { "enum": ["FOREMAN", "SMITH", "INSPECTOR", "AUDITOR", "ANALYST", "PLANNER", "CHIEF", "GOVERNOR"] },
                        "details": { "type": "string" },
                        "type": { "type": "string", "default": "AUDIT" }
                    },
                    "required": ["global_id", "details"]
                }
            }
        ]
    })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    _scope: Option<String>,
) -> serde_json::Value {
    match name {
        "sync_facility" => {
            let sync_tool = SyncTool::new(project_root);
            match sync_tool.sync() {
                Ok(report) => tool_result(report.to_string()),
                Err(e) => tool_error(format!("Synchronization failure: {}", e)),
            }
        }
        "set_facility_phase" => {
            // Project phase is now derived from Registry State (Single Truth model).
            // This tool remains for backward compatibility but performs no manual updates.
            tool_result(
                "Project phase is derived automatically from Registry state. Manual override disabled.",
            )
        }
        "verify_module_health" => {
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
        "read_pulse" => {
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
        "write_pulse" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let incoming: registry::TaskPulse =
                match serde_json::from_value(arguments["state"].clone()) {
                    Ok(s) => s,
                    Err(e) => return tool_error(format!("Invalid pulse state format: {}", e)),
                };

            let mut current =
                registry::TaskPulse::read(project_root, global_id).unwrap_or_default();
            current.patch(incoming);

            match current.write(project_root, global_id) {
                Ok(_) => tool_result("Pulse state patched successfully"),
                Err(e) => tool_error(format!("Failed to write pulse state: {}", e)),
            }
        }
        "patch_pulse" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error(
                    "Missing required parameter: global_id (Ensure you are not using task_id)",
                );
            };
            let patch = arguments["patch"].clone();

            match registry::TaskPulse::write_patch(project_root, global_id, patch, role) {
                Ok(_) => tool_result("Pulse state patched successfully"),
                Err(e) => tool_error(format!("Failed to patch pulse state: {}", e)),
            }
        }
        "transition_pulse_phase" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error("Missing required parameter: global_id");
            };
            let from_phase: registry::PulsePhase =
                match serde_json::from_value(arguments["from_phase"].clone()) {
                    Ok(p) => p,
                    Err(e) => return tool_error(format!("Invalid from_phase: {}", e)),
                };
            let to_phase: registry::PulsePhase =
                match serde_json::from_value(arguments["to_phase"].clone()) {
                    Ok(p) => p,
                    Err(e) => return tool_error(format!("Invalid to_phase: {}", e)),
                };

            match registry::TaskPulse::transition_phase(
                project_root,
                global_id,
                from_phase,
                to_phase,
                role,
            ) {
                Ok(_) => tool_result(format!("Phase transitioned to {}", to_phase)),
                Err(e) => tool_error(format!("Phase transition failure: {}", e)),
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
            let patch = arguments["patch"].clone();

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
                global_id: global_id.clone(),
                requirement_id: req_id,
                caller,
            };

            let log_path = if let Some(ref gid) = global_id {
                project_root
                    .join("forge/.runtime/tasks")
                    .join(gid)
                    .join("audit.log")
            } else {
                project_root.join("forge/.runtime/audit/audit.log")
            };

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
        "read_findings" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error("Missing required parameter: global_id");
            };
            match registry::TaskPulse::read_findings(project_root, global_id) {
                Ok(findings) => tool_result(findings),
                Err(e) => tool_error(format!("Failed to read findings: {}", e)),
            }
        }
        "append_finding" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error("Missing required parameter: global_id");
            };
            let Some(type_str) = arguments["type"].as_str() else {
                return tool_error("Missing required parameter: type");
            };
            let Some(details) = arguments["details"].as_str() else {
                return tool_error("Missing required parameter: details");
            };

            let entry_type = match type_str {
                "VERDICT" => registry::pulse::FindingType::Verdict,
                "CHECKPOINT" => registry::pulse::FindingType::Checkpoint,
                "LESSON" => registry::pulse::FindingType::Lesson,
                "STATE_CHANGE" => registry::pulse::FindingType::StateChange,
                _ => return tool_error(format!("Invalid finding type: {}", type_str)),
            };

            if entry_type == registry::pulse::FindingType::Verdict
                && arguments["verdict"].as_str().is_none()
            {
                return tool_error("verdict is required for type VERDICT");
            }

            let agent = arguments["agent"]
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    role.map(|r| r.to_string())
                        .unwrap_or_else(|| "UNKNOWN".to_string())
                });

            let timestamp_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();

            let entry = registry::pulse::FindingLogEntry {
                timestamp_secs,
                agent,
                entry_type,
                verdict: arguments["verdict"].as_str().map(|s| s.to_string()),
                details: details.to_string(),
                data: arguments["data"].as_object().map(|o| serde_json::json!(o)),
                extra: std::collections::BTreeMap::new(),
            };

            match registry::TaskPulse::append_finding(project_root, global_id, entry) {
                Ok(_) => tool_result("Finding appended successfully"),
                Err(e) => tool_error(format!("Failed to append finding: {}", e)),
            }
        }
        "append_audit" => {
            let Some(global_id) = arguments["global_id"].as_str() else {
                return tool_error("Missing required parameter: global_id");
            };
            let Some(details) = arguments["details"].as_str() else {
                return tool_error("Missing required parameter: details");
            };

            let agent = arguments["agent"]
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    role.map(|r| r.to_string())
                        .unwrap_or_else(|| "UNKNOWN".to_string())
                });

            let audit_type = arguments["type"].as_str().unwrap_or("AUDIT");

            let logger = forge_core::audit::AuditLog::new(project_root);
            match logger.append_custom_audit(global_id, &agent, details, audit_type) {
                Ok(_) => tool_result("Audit entry appended successfully"),
                Err(e) => tool_error(format!("Failed to append audit entry: {}", e)),
            }
        }
        _ => tool_error(format!("Unknown system tool: {}", name)),
    }
}
