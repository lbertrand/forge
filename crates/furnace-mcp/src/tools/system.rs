pub use crate::tools::system_list::list_tools;

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<String>,
) -> serde_json::Value {
    if arguments.get("global_id").is_some() {
        return crate::tools::tool_error(
            "global_id is deprecated and removed. Use specification_id, blueprint_id, and/or task_id.",
        );
    }

    let scope_ref = scope.as_deref();
    match name {
        "read_pulse" => handle_read_pulse(arguments, project_root, scope_ref),
        "patch_pulse" => handle_patch_pulse(arguments, project_root, role, scope_ref),
        "transition_pulse_phase" => {
            handle_transition_pulse_phase(arguments, project_root, role, scope_ref)
        }
        "read_crisis" => handle_read_crisis(arguments, project_root, scope_ref),
        "patch_crisis" => handle_patch_crisis(arguments, project_root, scope_ref),
        "read_audit_log" => handle_read_audit_log(arguments, project_root, scope_ref),
        "read_findings" => handle_read_findings(arguments, project_root, scope_ref),
        "append_finding" => handle_append_finding(arguments, project_root, role, scope_ref),
        "append_audit" => handle_append_audit(arguments, project_root, role, scope_ref),
        _ => crate::tools::tool_error(format!("Unknown system tool: {name}")),
    }
}

fn handle_read_pulse(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    match forge_core::registry::TaskPulse::read(project_root, &gid) {
        Ok(p) => crate::tools::tool_result(p),
        Err(e) => crate::tools::tool_error(format!("Failed to read pulse state: {e}")),
    }
}

fn handle_patch_pulse(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    let patch = arguments["patch"].clone();

    match forge_core::registry::TaskPulse::write_patch(project_root, &gid, patch, role) {
        Ok(()) => crate::tools::tool_result("Pulse state patched successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to patch pulse state: {e}")),
    }
}

fn handle_transition_pulse_phase(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    use serde::Deserialize;
    let from_phase: forge_core::registry::PulsePhase =
        match forge_core::registry::PulsePhase::deserialize(&arguments["from_phase"]) {
            Ok(p) => p,
            Err(e) => return crate::tools::tool_error(format!("Invalid from_phase: {e}")),
        };
    let to_phase: forge_core::registry::PulsePhase =
        match forge_core::registry::PulsePhase::deserialize(&arguments["to_phase"]) {
            Ok(p) => p,
            Err(e) => return crate::tools::tool_error(format!("Invalid to_phase: {e}")),
        };

    match forge_core::registry::TaskPulse::transition_phase(
        project_root,
        &gid,
        from_phase,
        to_phase,
        role,
    ) {
        Ok(()) => crate::tools::tool_result(format!("Phase transitioned to {to_phase}")),
        Err(e) => crate::tools::tool_error(format!("Phase transition failure: {e}")),
    }
}

fn handle_read_crisis(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    match forge_core::registry::read_crisis(project_root, &gid) {
        Ok(c) => crate::tools::tool_result(c),
        Err(e) => crate::tools::tool_error(format!("Failed to read crisis report: {e}")),
    }
}

fn handle_patch_crisis(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    let patch = arguments["patch"].clone();

    match forge_core::registry::patch_crisis(project_root, &gid, patch) {
        Ok(()) => crate::tools::tool_result("Crisis report patched successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to patch crisis report: {e}")),
    }
}

fn handle_read_audit_log(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<&str>,
) -> serde_json::Value {
    let gid = forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope)
        .ok()
        .and_then(|id| {
            if id.validate_task().is_ok() {
                Some(id.to_canonical_id())
            } else {
                None
            }
        });
    let agent = arguments["agent"].as_str().map(String::from);
    let since_secs = arguments["since_secs"].as_u64();

    let filter = forge_core::pure::audit::AuditFilter {
        global_id: gid.clone(),
        agent,
        since_secs,
    };

    let log_path = if let Some(ref id) = gid {
        project_root
            .join("forge/_runtime/tasks")
            .join(id)
            .join("audit.log")
    } else {
        project_root.join("forge/_runtime/audit/audit.log")
    };

    if !log_path.exists() {
        return crate::tools::tool_result(
            serde_json::json!({ "entries": Vec::<serde_json::Value>::new() }),
        );
    }

    let engine = forge_core::pure::migration::get_migration_engine();
    let content = match std::fs::read_to_string(log_path) {
        Ok(c) => c,
        Err(e) => return crate::tools::tool_error(format!("Failed to read audit log: {e}")),
    };

    let mut entries = Vec::new();
    for line in content.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => return crate::tools::tool_error(format!("JSON parse error: {e}")),
        };
        let migrated = match engine.migrate(value) {
            Ok(v) => v,
            Err(e) => return crate::tools::tool_error(format!("Migration failure: {e}")),
        };
        let entry: forge_core::pure::audit::AuditEntry = match serde_json::from_value(migrated) {
            Ok(e) => e,
            Err(e) => {
                return crate::tools::tool_error(format!("AuditEntry deserialization error: {e}"));
            }
        };

        if filter.matches(&entry) {
            match serde_json::to_value(entry) {
                Ok(v) => entries.push(v),
                Err(e) => {
                    return crate::tools::tool_error(format!(
                        "AuditEntry serialization error: {e}"
                    ));
                }
            }
        }
    }

    // RE-64: Wrap in an object to satisfy schema-driven parsers that expect records, not bare arrays.
    crate::tools::tool_result(serde_json::json!({ "entries": entries }))
}

fn handle_read_findings(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    match forge_core::registry::TaskPulse::read_findings(project_root, &gid) {
        Ok(findings) => {
            // RE-64: Wrap in an object to satisfy schema-driven parsers.
            crate::tools::tool_result(serde_json::json!({ "findings": findings }))
        }
        Err(e) => crate::tools::tool_error(format!("Failed to read findings: {e}")),
    }
}

fn handle_append_finding(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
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
        _ => return crate::tools::tool_error(format!("Invalid finding type: {type_str}")),
    };

    if entry_type == forge_core::registry::pulse::FindingType::Verdict
        && arguments["verdict"].as_str().is_none()
    {
        return crate::tools::tool_error("verdict is required for type VERDICT");
    }

    let agent = arguments["agent"].as_str().map_or_else(
        || role.map_or_else(|| "UNKNOWN".to_string(), |r| r.to_string()),
        std::string::ToString::to_string,
    );

    let timestamp_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let finding_class = match arguments["finding_class"].as_str() {
        Some("PLAN_CORRECTNESS") => {
            Some(forge_core::registry::pulse::FindingClass::PlanCorrectness)
        }
        Some("VERIFICATION_HARDENING") => {
            Some(forge_core::registry::pulse::FindingClass::VerificationHardening)
        }
        _ => None,
    };

    let entry = forge_core::registry::pulse::FindingLogEntry {
        timestamp_secs,
        schema_version: forge_core::pure::migration::CURRENT_SCHEMA_VERSION,
        agent,
        entry_type,
        finding_class,
        verdict: arguments["verdict"]
            .as_str()
            .map(std::string::ToString::to_string),
        details: details.to_string(),
        data: arguments["data"].as_object().map(|o| serde_json::json!(o)),
        extra: std::collections::BTreeMap::new(),
    };

    match forge_core::registry::TaskPulse::append_finding(project_root, &gid, entry) {
        Ok(()) => crate::tools::tool_result("Finding appended successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to append finding: {e}")),
    }
}

fn handle_append_audit(
    arguments: &serde_json::Value,
    project_root: &std::path::Path,
    role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<&str>,
) -> serde_json::Value {
    let identity =
        match forge_core::pure::identity::FacilityIdentity::from_json_or_scope(arguments, scope) {
            Ok(id) => id,
            Err(e) => return crate::tools::tool_error(e.to_string()),
        };
    if let Err(e) = identity.validate_task() {
        return crate::tools::tool_error(e.to_string());
    }
    let gid = identity.to_canonical_id();
    let Some(details) = arguments["details"].as_str() else {
        return crate::tools::tool_error("Missing required parameter: details");
    };

    let agent = arguments["agent"].as_str().map_or_else(
        || role.map_or_else(|| "UNKNOWN".to_string(), |r| r.to_string()),
        std::string::ToString::to_string,
    );

    let audit_type = arguments["type"].as_str().unwrap_or("AUDIT");

    let logger = forge_core::audit::AuditLog::new(project_root);
    match logger.append_custom_audit(&gid, &agent, details, audit_type) {
        Ok(()) => crate::tools::tool_result("Audit entry appended successfully"),
        Err(e) => crate::tools::tool_error(format!("Failed to append audit entry: {e}")),
    }
}
