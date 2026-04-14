use crate::tools;
use forge_core::pure::task_machine::role::AgentRole;

use std::path::Path;

fn get_role() -> Option<AgentRole> {
    std::env::var("FORGE_AGENT_ROLE").ok().and_then(|s| {
        match s.to_uppercase().as_str() {
            "FOREMAN" => Some(AgentRole::Foreman),
            "SMITH" => Some(AgentRole::Smith),
            "INSPECTOR" => Some(AgentRole::Inspector),
            "AUDITOR" => Some(AgentRole::Auditor),
            "ANALYST" => Some(AgentRole::Analyst),
            "PLANNER" => Some(AgentRole::Planner),
            "CHIEF" => Some(AgentRole::Chief),
            "GOVERNOR" => Some(AgentRole::Governor),
            _ => None,
        }
    })
}

pub fn list_tools() -> serde_json::Value {
    let role = get_role();
    let mut tools_val = tools::list_tools();
    if let Some(role) = role {
        if let Some(tools_array) = tools_val["tools"].as_array_mut() {
            tools_array.retain(|t| {
                if let Some(name) = t["name"].as_str() {
                    role.is_tool_permitted(name)
                } else {
                    false
                }
            });
        }
    }
    tools_val
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
) -> serde_json::Value {
    if let Some(role) = get_role() {
        if !role.is_tool_permitted(name) {
            return tools::tool_error(format!(
                "ACCESS_DENIED: Role {} is not permitted to call {}.",
                role, name
            ));
        }
    }

    tools::call_tool(name, arguments, project_root).await
}
