use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentRole {
    Foreman,
    Smith,
    Inspector,
    Auditor,
    Analyst,
    Planner,
    Chief,
    Governor,
}

impl AgentRole {
    pub fn is_tool_permitted(&self, tool_name: &str) -> bool {
        // System tools and verification tools are generally permitted for all roles
        match tool_name {
            "list_directory"
            | "read_file"
            | "grep_search"
            | "glob"
            | "replace"
            | "write_file"
            | "run_shell_command"
            | "web_fetch"
            | "google_web_search"
            | "activate_skill"
            | "verify_ears"
            | "verify_bdd"
            | "verify_coverage"
            | "verify_mutation"
            | "verify_purity"
            | "verify_modularity"
            | "verify_module_health"
            | "read_audit_log"
            | "read_crisis" => return true,
            _ => {}
        }

        match self {
            AgentRole::Smith => matches!(
                tool_name,
                "read_task"
                    | "read_pulse"
                    | "patch_pulse"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
            ),
            AgentRole::Inspector | AgentRole::Auditor => matches!(
                tool_name,
                "read_task"
                    | "read_pulse"
                    | "patch_pulse"
                    | "append_finding"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
            ),
            AgentRole::Foreman => matches!(
                tool_name,
                "read_task"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_task"
                    | "append_finding"
                    | "read_specification"
                    | "read_blueprint"
                    | "sync_facility"
                    | "append_audit"
            ),
            AgentRole::Chief => matches!(
                tool_name,
                "read_task"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_task"
                    | "append_finding"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
            ),
            AgentRole::Planner => matches!(
                tool_name,
                "read_task"
                    | "read_pulse"
                    | "patch_pulse"
                    | "write_task"
                    | "write_blueprint"
                    | "write_specification"
                    | "patch_manifest"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
            ),
            AgentRole::Analyst => matches!(
                tool_name,
                "read_task"
                    | "read_pulse"
                    | "patch_pulse"
                    | "write_specification"
                    | "patch_manifest"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
            ),
            AgentRole::Governor => matches!(
                tool_name,
                "read_manifest"
                    | "patch_manifest"
                    | "transition_task"
                    | "read_task"
                    | "read_pulse"
                    | "sync_facility"
            ),
        }
    }
}

impl std::fmt::Display for AgentRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            AgentRole::Foreman => "FOREMAN",
            AgentRole::Smith => "SMITH",
            AgentRole::Inspector => "INSPECTOR",
            AgentRole::Auditor => "AUDITOR",
            AgentRole::Analyst => "ANALYST",
            AgentRole::Planner => "PLANNER",
            AgentRole::Chief => "CHIEF",
            AgentRole::Governor => "GOVERNOR",
        };
        write!(f, "{}", s)
    }
}
