use crate::tools;
use forge_core::pure::task_machine::role::AgentRole;

use std::path::Path;

pub fn list_tools(role: Option<AgentRole>) -> serde_json::Value {
    let mut tools_val = tools::list_tools();
    if let Some(role) = role
        && let Some(tools_array) = tools_val["tools"].as_array_mut()
    {
        tools_array.retain(|t| {
            if let Some(name) = t["name"].as_str() {
                role.is_tool_permitted(name)
            } else {
                false
            }
        });
    }
    tools_val
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    metadata: Option<crate::state::SessionMetadata>,
) -> serde_json::Value {
    let role = metadata.as_ref().map(|m| m.role);
    let scope = metadata.as_ref().and_then(|m| m.scope.clone());

    if let Some(role) = role
        && !role.is_tool_permitted(name)
    {
        return tools::tool_error(format!(
            "ACCESS_DENIED: Role {role} is not permitted to use tool '{name}'"
        ));
    }

    // Enforce transition limits (RE-42 Hardening)
    if let Some(metadata) = &metadata {
        let count = metadata
            .transition_call_count
            .load(std::sync::atomic::Ordering::SeqCst);

        // 1. Block multiple transitions
        if (name == "transition_task" || name == "transition_pulse_phase")
            && !matches!(
                metadata.role,
                forge_core::pure::task_machine::role::AgentRole::Governor
                    | forge_core::pure::task_machine::role::AgentRole::Planner
            )
            && count >= 1
        {
            return tools::tool_error(format!(
                "ACCESS_DENIED: Role {:?} has already performed a transition in this pulse. Baton protocol violation. You MUST yield now.",
                metadata.role
            ));
        }

        // 2. Post-transition Lock: Block all mutating tools if a transition has already occurred
        if count >= 1
            && !matches!(
                metadata.role,
                forge_core::pure::task_machine::role::AgentRole::Governor
                    | forge_core::pure::task_machine::role::AgentRole::Planner
            )
            && matches!(
                name,
                "write_task_definition"
                    | "patch_pulse"
                    | "write_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "append_finding"
                    | "append_audit"
                    | "patch_crisis"
                    | "write_crisis"
                    | "run_shell_command"
                    | "industrial_merge"
            )
        {
            return tools::tool_error(format!(
                "ACCESS_DENIED: Role {:?} has already passed the baton. The pulse is now in a READ-ONLY state for this session. You MUST yield now.",
                metadata.role
            ));
        }
    }

    // Scope enforcement (RE-9)
    // Applies to: patch_task, write_task, transition_task, patch_pulse, append_finding
    // GOVERNOR and PLANNER (for registry writes) are exempt
    if role != Some(AgentRole::Governor)
        && (role != Some(AgentRole::Planner) || name == "transition_task")
        && matches!(
            name,
            "write_task_definition"
                | "transition_task"
                | "transition_pulse_phase"
                | "patch_pulse"
                | "write_pulse"
                | "patch_crisis"
                | "write_crisis"
                | "append_finding"
                | "append_audit"
                | "industrial_merge"
        )
        && let Some(ref scope) = scope
    {
        let target_global_id = if matches!(
            name,
            "patch_pulse"
                | "write_pulse"
                | "patch_crisis"
                | "write_crisis"
                | "append_finding"
                | "industrial_merge"
        ) {
            arguments["global_id"]
                .as_str()
                .map(std::string::ToString::to_string)
        } else {
            let target_spec = arguments["specification_id"].as_str();
            let target_bp = arguments["blueprint_id"].as_str();
            let target_task = arguments["task_id"].as_str();

            if let (Some(ts), Some(tb), Some(tt)) = (target_spec, target_bp, target_task) {
                Some(format!("{ts}-{tb}-{tt}"))
            } else {
                None
            }
        };

        if let Some(target) = target_global_id
            && target != *scope
        {
            return tools::tool_error(format!(
                "SCOPE_VIOLATION: Agent scoped to {scope} cannot modify {target}."
            ));
        }
    }

    let res = tools::call_tool(name, arguments, project_root, role, scope).await;

    // Increment transition counter only on success
    if let Some(metadata) = &metadata
        && !res["isError"].as_bool().unwrap_or(false)
        && (name == "transition_task" || name == "transition_pulse_phase")
        && !matches!(
            metadata.role,
            forge_core::pure::task_machine::role::AgentRole::Governor
                | forge_core::pure::task_machine::role::AgentRole::Planner
        )
    {
        metadata
            .transition_call_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    res
}
