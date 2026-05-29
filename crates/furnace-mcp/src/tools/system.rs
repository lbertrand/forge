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
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    _scope: Option<String>,
) -> serde_json::Value {
    match name {
        "sync_facility" => handle_sync_facility(project_root),
        "set_facility_phase" => handle_set_facility_phase(),
        "verify_module_health" => handle_verify_module_health(arguments, project_root),
        "read_pulse" => handle_read_pulse(arguments, project_root),
        "write_pulse" => handle_write_pulse(arguments, project_root),
        "patch_pulse" => handle_patch_pulse(arguments, project_root, role),
        "transition_pulse_phase" => handle_transition_pulse_phase(arguments, project_root, role),
        "read_crisis" => handle_read_crisis(arguments, project_root),
        "write_crisis" => handle_write_crisis(arguments, project_root),
        "patch_crisis" => handle_patch_crisis(arguments, project_root),
        "read_audit_log" => handle_read_audit_log(arguments, project_root),
        "read_findings" => handle_read_findings(arguments, project_root),
        "append_finding" => handle_append_finding(arguments, project_root, role),
        "append_audit" => handle_append_audit(arguments, project_root, role),
        _ => crate::tools::tool_error(format!("Unknown system tool: {}", name)),
    }
}

fn handle_sync_facility(project_root: &std::path::Path) -> serde_json::Value {
    let sync_tool = forge_core::sync::SyncTool::new(project_root);
    match sync_tool.sync() {
        Ok(report) => crate::tools::tool_result(report.to_string()),
        Err(e) => crate::tools::tool_error(format!("Synchronization failure: {}", e)),
    }
}

fn handle_set_facility_phase() -> serde_json::Value {
    crate::tools::tool_result(
        "Project phase is derived automatically from Registry state. Manual override disabled.",
    )
}

fn handle_verify_module_health(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(path_str) = arguments["path"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: path");
    };
    let full_path = project_root.join(path_str);
    if !full_path.exists() {
        return crate::tools::tool_error("File not found");
    }

    let manifest_path = project_root.join("forge/registry/manifest.json");
    let (limit, test_limit) = if let Ok(m) = forge_core::registry::read_manifest(&manifest_path) {
        (
            m.config.modularity.max_file_lines,
            m.config.modularity.max_test_file_lines,
        )
    } else {
        (500, 1500)
    };

    match forge_core::validator::ModularityValidator::check_file_health(
        &full_path, limit, test_limit,
    ) {
        Ok(report) => crate::tools::tool_result(report),
        Err(e) => crate::tools::tool_error(format!("Modularity analysis failure: {}", e)),
    }
}

fn handle_read_pulse(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error(
            "Missing required parameter: global_id (Ensure you are not using task_id)",
        );
    };
    match forge_core::registry::TaskPulse::read(project_root, global_id) {
        Ok(p) => crate::tools::tool_result(p),
        Err(e) => crate::tools::tool_error(format!("Failed to read pulse state: {}", e)),
    }
}

fn handle_write_pulse(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error(
            "Missing required parameter: global_id (Ensure you are not using task_id)",
        );
    };
    let incoming: forge_core::registry::TaskPulse =
        match serde_json::from_value(arguments["state"].clone()) {
            Ok(s) => s,
            Err(e) => {
                return crate::tools::tool_error(format!("Invalid pulse state format: {}", e));
            }
        };

    let mut current =
        forge_core::registry::TaskPulse::read(project_root, global_id).unwrap_or_default();
    current.patch(incoming);

    match current.write(project_root, global_id) {
        Ok(_) => crate::tools::tool_result("Pulse state patched successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to write pulse state: {}", e)),
    }
}

fn handle_patch_pulse(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error(
            "Missing required parameter: global_id (Ensure you are not using task_id)",
        );
    };
    let patch = arguments["patch"].clone();

    match forge_core::registry::TaskPulse::write_patch(project_root, global_id, patch, role) {
        Ok(_) => crate::tools::tool_result("Pulse state patched successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to patch pulse state: {}", e)),
    }
}

fn handle_transition_pulse_phase(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: global_id");
    };
    let from_phase: forge_core::registry::PulsePhase =
        match serde_json::from_value(arguments["from_phase"].clone()) {
            Ok(p) => p,
            Err(e) => return crate::tools::tool_error(format!("Invalid from_phase: {}", e)),
        };
    let to_phase: forge_core::registry::PulsePhase =
        match serde_json::from_value(arguments["to_phase"].clone()) {
            Ok(p) => p,
            Err(e) => return crate::tools::tool_error(format!("Invalid to_phase: {}", e)),
        };

    match forge_core::registry::TaskPulse::transition_phase(
        project_root,
        global_id,
        from_phase,
        to_phase,
        role,
    ) {
        Ok(_) => crate::tools::tool_result(format!("Phase transitioned to {}", to_phase)),
        Err(e) => crate::tools::tool_error(format!("Phase transition failure: {}", e)),
    }
}

fn handle_read_crisis(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error(
            "Missing required parameter: global_id (Ensure you are not using task_id)",
        );
    };
    match forge_core::registry::read_crisis(project_root, global_id) {
        Ok(c) => crate::tools::tool_result(c),
        Err(e) => crate::tools::tool_error(format!("Failed to read crisis report: {}", e)),
    }
}

fn handle_write_crisis(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error(
            "Missing required parameter: global_id (Ensure you are not using task_id)",
        );
    };
    let crisis: forge_core::registry::Crisis =
        match serde_json::from_value(arguments["crisis"].clone()) {
            Ok(c) => c,
            Err(e) => return crate::tools::tool_error(format!("Invalid crisis format: {}", e)),
        };

    if global_id != crisis.global_id {
        return crate::tools::tool_error(format!(
            "global_id mismatch: {} vs {}",
            global_id, crisis.global_id
        ));
    }

    match forge_core::registry::write_crisis(project_root, &crisis) {
        Ok(_) => crate::tools::tool_result("Crisis report updated successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to write crisis report: {}", e)),
    }
}

fn handle_patch_crisis(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error(
            "Missing required parameter: global_id (Ensure you are not using task_id)",
        );
    };
    let patch = arguments["patch"].clone();

    match forge_core::registry::patch_crisis(project_root, global_id, patch) {
        Ok(_) => crate::tools::tool_result("Crisis report patched successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to patch crisis report: {}", e)),
    }
}

fn handle_read_audit_log(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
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
            .join("forge/_runtime/tasks")
            .join(gid)
            .join("audit.log")
    } else {
        project_root.join("forge/_runtime/audit/audit.log")
    };

    if !log_path.exists() {
        return crate::tools::tool_result::<Vec<serde_json::Value>>(vec![]);
    }

    let entries: Vec<serde_json::Value> = std::fs::read_to_string(log_path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<forge_core::pure::audit::AuditEntry>(line).ok())
        .filter(|entry| filter.matches(entry))
        .map(|entry| serde_json::to_value(entry).unwrap())
        .collect();
    crate::tools::tool_result(entries)
}

fn handle_read_findings(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: global_id");
    };
    match forge_core::registry::TaskPulse::read_findings(project_root, global_id) {
        Ok(findings) => crate::tools::tool_result(findings),
        Err(e) => crate::tools::tool_error(format!("Failed to read findings: {}", e)),
    }
}

fn handle_append_finding(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: global_id");
    };
    let Some(type_str) = arguments["type"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: type");
    };
    let Some(details) = arguments["details"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: details");
    };

    let entry_type = match type_str {
        "VERDICT" => forge_core::registry::pulse::FindingType::Verdict,
        "CHECKPOINT" => forge_core::registry::pulse::FindingType::Checkpoint,
        "LESSON" => forge_core::registry::pulse::FindingType::Lesson,
        "STATE_CHANGE" => forge_core::registry::pulse::FindingType::StateChange,
        _ => return crate::tools::tool_error(format!("Invalid finding type: {}", type_str)),
    };

    if entry_type == forge_core::registry::pulse::FindingType::Verdict
        && arguments["verdict"].as_str().is_none()
    {
        return crate::tools::tool_error("verdict is required for type VERDICT");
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

    let entry = forge_core::registry::pulse::FindingLogEntry {
        timestamp_secs,
        agent,
        entry_type,
        verdict: arguments["verdict"].as_str().map(|s| s.to_string()),
        details: details.to_string(),
        data: arguments["data"].as_object().map(|o| serde_json::json!(o)),
        extra: std::collections::BTreeMap::new(),
    };

    match forge_core::registry::TaskPulse::append_finding(project_root, global_id, entry) {
        Ok(_) => crate::tools::tool_result("Finding appended successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to append finding: {}", e)),
    }
}

fn handle_append_audit(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
) -> serde_json::Value {
    let Some(global_id) = arguments["global_id"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: global_id");
    };
    let Some(details) = arguments["details"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: details");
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
        Ok(_) => crate::tools::tool_result("Audit entry appended successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to append audit entry: {}", e)),
    }
}
