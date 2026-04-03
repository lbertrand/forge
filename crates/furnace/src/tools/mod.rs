pub mod agent;
pub mod registry;
pub mod system;
pub mod verification;
pub mod workspace;

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
#[cfg(test)]
mod system_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod verification_tests;
#[cfg(test)]
mod workspace_tests;

use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    let mut tools = Vec::new();

    if let serde_json::Value::Array(t) = registry::list_tools()["tools"].clone() {
        tools.extend(t);
    }
    if let serde_json::Value::Array(t) = workspace::list_tools()["tools"].clone() {
        tools.extend(t);
    }
    if let serde_json::Value::Array(t) = verification::list_tools()["tools"].clone() {
        tools.extend(t);
    }
    if let serde_json::Value::Array(t) = agent::list_tools()["tools"].clone() {
        tools.extend(t);
    }
    if let serde_json::Value::Array(t) = system::list_tools()["tools"].clone() {
        tools.extend(t);
    }

    serde_json::json!({ "tools": tools })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
) -> serde_json::Value {
    match name {
        // Registry Tools
        "read_manifest"
        | "write_manifest"
        | "read_specification"
        | "write_specification"
        | "read_blueprint"
        | "write_blueprint"
        | "read_task"
        | "write_task" => registry::call_tool(name, arguments, project_root).await,

        // Workspace Tools
        "add_worktree" | "remove_worktree" | "prune_worktree" | "sanitize" => {
            workspace::call_tool(name, arguments, project_root).await
        }

        // Validation Tools
        "verify_ears" | "verify_bdd" | "verify_coverage" | "verify_mutation" | "verify_purity"
        | "verify_modularity" => verification::call_tool(name, arguments, project_root).await,

        // Agent Tools
        "subagent" => agent::call_tool(name, arguments, project_root).await,

        // System Tools
        "facility_sync"
        | "facility_set_phase"
        | "check_module_health"
        | "read_pulse_state"
        | "write_pulse_state"
        | "read_audit_log" => system::call_tool(name, arguments, project_root).await,

        _ => tool_error(format!("Unknown tool: {}", name)),
    }
}

pub fn tool_result<T: serde::Serialize>(val: T) -> serde_json::Value {
    // If it's already a string, don't re-serialize it (which adds quotes)
    let text = if let Some(s) = serde_json::to_value(&val).unwrap().as_str() {
        s.to_string()
    } else {
        serde_json::to_string_pretty(&val).unwrap()
    };

    serde_json::json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

pub fn tool_error(msg: impl Into<String>) -> serde_json::Value {
    serde_json::json!({
        "content": [{ "type": "text", "text": msg.into() }],
        "isError": true
    })
}
#[cfg(test)]
mod registry_tests;
