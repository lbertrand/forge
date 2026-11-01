pub mod registry;
pub mod spec_task_tools;
pub mod system;
pub mod system_list;
pub mod verification;
pub mod workspace;

#[cfg(test)]
mod merge_tests;
#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod system_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod verification_tests;
#[cfg(test)]
mod workspace_tests;

use forge_core::pure::task_machine::role::AgentRole;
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
    if let serde_json::Value::Array(t) = system::list_tools()["tools"].clone() {
        tools.extend(t);
    }

    serde_json::json!({ "tools": tools })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    role: Option<AgentRole>,
    scope: Option<String>,
) -> serde_json::Value {
    if arguments.get("global_id").is_some() {
        return tool_error(
            "global_id is deprecated and removed. Use specification_id, blueprint_id, and/or task_id.",
        );
    }

    match name {
        // Registry Tools
        "read_manifest"
        | "read_gates"
        | "read_specification"
        | "write_specification"
        | "read_blueprint"
        | "write_blueprint"
        | "read_task_definition"
        | "write_task_definition"
        | "patch_manifest"
        | "transition_task"
        | "industrial_merge" => {
            registry::call_tool(name, arguments, project_root, role, scope).await
        }

        // Workspace Tools
        "add_worktree" | "remove_worktree" | "prune_worktree" | "sanitize" => {
            workspace::call_tool(name, arguments, project_root, role, scope).await
        }

        // Validation Tools
        "verify_ears" | "verify_bdd" | "verify_coverage" | "verify_mutation" | "verify_purity"
        | "verify_modularity" => {
            verification::call_tool(name, arguments, project_root, role, scope).await
        }

        // System Tools
        "read_pulse"
        | "patch_pulse"
        | "transition_pulse_phase"
        | "read_crisis"
        | "patch_crisis"
        | "read_audit_log"
        | "read_findings"
        | "append_finding"
        | "append_audit" => system::call_tool(name, arguments, project_root, role, scope).await,

        _ => tool_error(format!("Unknown tool: {name}")),
    }
}

pub fn tool_result<T: serde::Serialize>(val: T) -> serde_json::Value {
    let val_json = serde_json::to_value(&val).unwrap();
    let text = match val_json {
        serde_json::Value::String(s) => s,
        other => serde_json::to_string_pretty(&other).unwrap(),
    };

    serde_json::json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

pub fn tool_error(msg: impl Into<String>) -> serde_json::Value {
    let message: String = msg.into();
    serde_json::json!({
        "content": [{ "type": "text", "text": format!("FURNACE_ERROR: {}", message) }],
        "isError": true
    })
}
