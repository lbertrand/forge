use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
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
    Integrator,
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
            AgentRole::Integrator => "INTEGRATOR",
        };
        write!(f, "{}", s)
    }
}

impl AgentRole {
    pub fn is_tool_permitted(&self, name: &str) -> bool {
        match self {
            AgentRole::Integrator => matches!(
                name,
                "read_task_definition"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "read_specification"
                    | "read_blueprint"
                    | "read_manifest"
                    | "patch_manifest"
                    | "sync_facility"
                    | "add_worktree"
                    | "remove_worktree"
                    | "prune_worktree"
                    | "sanitize"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
                    | "append_finding"
                    | "read_findings"
                    | "append_audit"
                    | "patch_crisis"
                    | "read_gates"
                    | "run_quality_gates"
                    | "industrial_merge"
            ),
            AgentRole::Smith => matches!(
                name,
                "read_task_definition"
                    | "read_gates"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_finding"
                    | "read_findings"
                    | "append_audit"
                    | "patch_crisis"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
                    | "verify_ears"
                    | "verify_bdd"
                    | "verify_coverage"
                    | "verify_mutation"
                    | "verify_purity"
                    | "verify_modularity"
                    | "verify_module_health"
            ),
            AgentRole::Inspector | AgentRole::Auditor => matches!(
                name,
                "read_task_definition"
                    | "read_gates"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "append_finding"
                    | "read_findings"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
                    | "patch_crisis"
                    | "verify_ears"
                    | "verify_bdd"
                    | "verify_coverage"
                    | "verify_mutation"
                    | "verify_purity"
                    | "verify_modularity"
                    | "verify_module_health"
                    | "read_crisis"
                    | "read_audit_log"
                    | "list_directory"
            ),
            AgentRole::Foreman => matches!(
                name,
                "read_task_definition"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "append_finding"
                    | "read_findings"
                    | "read_specification"
                    | "read_blueprint"
                    | "sync_facility"
                    | "append_audit"
                    | "add_worktree"
                    | "remove_worktree"
                    | "prune_worktree"
                    | "sanitize"
                    | "write_crisis"
                    | "patch_crisis"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
                    | "read_audit_log"
            ),
            AgentRole::Chief => matches!(
                name,
                "read_task_definition"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "append_finding"
                    | "read_findings"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
                    | "patch_crisis"
                    | "prune_worktree"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
                    | "read_audit_log"
            ),
            AgentRole::Planner => matches!(
                name,
                "read_task_definition"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "write_task_definition"
                    | "write_blueprint"
                    | "write_specification"
                    | "patch_manifest"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
                    | "read_manifest"
                    | "read_findings"
                    | "verify_ears"
                    | "verify_bdd"
                    | "patch_crisis"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
            ),
            AgentRole::Analyst => matches!(
                name,
                "read_task_definition"
                    | "read_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "write_specification"
                    | "patch_manifest"
                    | "read_specification"
                    | "read_blueprint"
                    | "append_audit"
                    | "read_manifest"
                    | "read_findings"
                    | "verify_ears"
                    | "verify_bdd"
                    | "patch_crisis"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
            ),
            AgentRole::Governor => matches!(
                name,
                "read_manifest"
                    | "patch_manifest"
                    | "transition_task"
                    | "read_task_definition"
                    | "read_pulse"
                    | "write_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "sync_facility"
                    | "read_specification"
                    | "read_blueprint"
                    | "read_crisis"
                    | "read_findings"
                    | "list_directory"
                    | "read_file"
                    | "run_shell_command"
                    | "grep_search"
                    | "glob"
                    | "add_worktree"
                    | "remove_worktree"
                    | "sanitize"
                    | "write_crisis"
                    | "patch_crisis"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smith_permissions() {
        let role = AgentRole::Smith;

        // Permitted
        assert!(role.is_tool_permitted("read_task_definition"));
        assert!(role.is_tool_permitted("read_pulse"));
        assert!(role.is_tool_permitted("patch_pulse"));
        assert!(role.is_tool_permitted("read_specification"));
        assert!(role.is_tool_permitted("read_blueprint"));
        assert!(role.is_tool_permitted("append_audit"));

        // Common tools
        assert!(role.is_tool_permitted("list_directory"));
        assert!(role.is_tool_permitted("read_file"));
        assert!(role.is_tool_permitted("verify_ears"));
        assert!(role.is_tool_permitted("read_gates"));
        assert!(role.is_tool_permitted("patch_crisis"));

        // Denied
        assert!(!role.is_tool_permitted("read_manifest"));
        assert!(!role.is_tool_permitted("write_manifest"));
        assert!(!role.is_tool_permitted("write_task_definition"));

        assert!(!role.is_tool_permitted("transition_task"));
        assert!(role.is_tool_permitted("append_finding"));
        assert!(!role.is_tool_permitted("add_worktree"));
    }

    #[test]
    fn test_foreman_permissions() {
        let role = AgentRole::Foreman;

        // Permitted
        assert!(role.is_tool_permitted("read_task_definition"));
        assert!(role.is_tool_permitted("transition_task"));
        assert!(role.is_tool_permitted("append_finding"));
        assert!(role.is_tool_permitted("sync_facility"));
        assert!(role.is_tool_permitted("append_audit"));
        assert!(role.is_tool_permitted("add_worktree"));
        assert!(role.is_tool_permitted("prune_worktree"));
        assert!(role.is_tool_permitted("write_crisis"));
        assert!(role.is_tool_permitted("patch_crisis"));
        assert!(role.is_tool_permitted("read_audit_log"));
        assert!(!role.is_tool_permitted("patch_manifest"));

        // Denied
        assert!(!role.is_tool_permitted("read_manifest"));
        assert!(!role.is_tool_permitted("write_manifest"));
        assert!(!role.is_tool_permitted("write_task_definition"));

        assert!(!role.is_tool_permitted("write_specification"));
    }

    #[test]
    fn test_governor_permissions() {
        let role = AgentRole::Governor;

        // Permitted
        assert!(role.is_tool_permitted("read_manifest"));
        assert!(role.is_tool_permitted("patch_manifest"));
        assert!(role.is_tool_permitted("transition_task"));
        assert!(role.is_tool_permitted("read_task_definition"));
        assert!(role.is_tool_permitted("sync_facility"));
        assert!(role.is_tool_permitted("add_worktree"));
        assert!(role.is_tool_permitted("write_crisis"));
        assert!(role.is_tool_permitted("patch_crisis"));

        // Common
        assert!(role.is_tool_permitted("read_pulse"));
        assert!(role.is_tool_permitted("read_crisis"));

        // Denied
        assert!(!role.is_tool_permitted("write_task_definition"));
        assert!(!role.is_tool_permitted("write_specification"));
        assert!(!role.is_tool_permitted("append_finding"));
    }

    #[test]
    fn test_planner_permissions() {
        let role = AgentRole::Planner;

        // Permitted
        assert!(role.is_tool_permitted("write_task_definition"));

        assert!(role.is_tool_permitted("write_blueprint"));
        assert!(role.is_tool_permitted("write_specification"));
        assert!(role.is_tool_permitted("patch_manifest"));
        assert!(role.is_tool_permitted("read_manifest"));
        assert!(role.is_tool_permitted("verify_ears"));
        assert!(role.is_tool_permitted("verify_bdd"));
        assert!(role.is_tool_permitted("patch_crisis"));
        assert!(role.is_tool_permitted("transition_task"));

        // Denied
        assert!(!role.is_tool_permitted("append_finding"));
        assert!(!role.is_tool_permitted("add_worktree"));
    }

    #[test]
    fn test_analyst_permissions() {
        let role = AgentRole::Analyst;

        // Permitted
        assert!(role.is_tool_permitted("write_specification"));
        assert!(role.is_tool_permitted("patch_manifest"));
        assert!(role.is_tool_permitted("read_specification"));
        assert!(role.is_tool_permitted("read_manifest"));
        assert!(role.is_tool_permitted("verify_ears"));
        assert!(role.is_tool_permitted("verify_bdd"));
        assert!(role.is_tool_permitted("patch_crisis"));

        // Denied
        assert!(!role.is_tool_permitted("write_task_definition"));
        assert!(!role.is_tool_permitted("transition_task"));
    }

    #[test]
    fn test_chief_permissions() {
        let role = AgentRole::Chief;

        // Permitted
        assert!(role.is_tool_permitted("read_task_definition"));
        assert!(role.is_tool_permitted("transition_task"));
        assert!(role.is_tool_permitted("append_finding"));
        assert!(role.is_tool_permitted("append_audit"));
        assert!(!role.is_tool_permitted("patch_manifest"));
        assert!(role.is_tool_permitted("patch_crisis"));
        assert!(role.is_tool_permitted("prune_worktree"));

        // Denied
        assert!(!role.is_tool_permitted("read_manifest"));
        assert!(!role.is_tool_permitted("write_manifest"));
        assert!(!role.is_tool_permitted("write_task_definition"));

        assert!(!role.is_tool_permitted("write_specification"));
    }

    #[test]
    fn test_inspector_auditor_permissions() {
        for role in [AgentRole::Inspector, AgentRole::Auditor] {
            // Permitted
            assert!(role.is_tool_permitted("read_task_definition"));
            assert!(role.is_tool_permitted("append_finding"));
            assert!(role.is_tool_permitted("append_audit"));
            assert!(role.is_tool_permitted("patch_pulse"));
            assert!(role.is_tool_permitted("read_gates"));
            assert!(role.is_tool_permitted("patch_crisis"));
            assert!(role.is_tool_permitted("read_crisis"));
            assert!(role.is_tool_permitted("read_audit_log"));
            assert!(role.is_tool_permitted("list_directory"));

            // Denied
            assert!(!role.is_tool_permitted("read_manifest"));
            assert!(!role.is_tool_permitted("write_manifest"));
            assert!(!role.is_tool_permitted("write_task_definition"));

            assert!(!role.is_tool_permitted("transition_task"));
            assert!(!role.is_tool_permitted("run_shell_command"));
            assert!(!role.is_tool_permitted("read_file"));
            assert!(!role.is_tool_permitted("grep_search"));
            assert!(!role.is_tool_permitted("glob"));
        }
    }

    #[test]
    fn test_integrator_permissions() {
        let role = AgentRole::Integrator;

        // Permitted registry & status tools
        assert!(role.is_tool_permitted("read_task_definition"));
        assert!(role.is_tool_permitted("read_pulse"));
        assert!(role.is_tool_permitted("patch_pulse"));
        assert!(role.is_tool_permitted("transition_pulse_phase"));
        assert!(role.is_tool_permitted("transition_task"));
        assert!(role.is_tool_permitted("read_specification"));
        assert!(role.is_tool_permitted("read_blueprint"));
        assert!(role.is_tool_permitted("read_manifest"));
        assert!(role.is_tool_permitted("patch_manifest"));
        assert!(role.is_tool_permitted("sync_facility"));
        assert!(role.is_tool_permitted("run_quality_gates"));
        assert!(role.is_tool_permitted("industrial_merge"));

        // Permitted shell and filesystem tools
        assert!(role.is_tool_permitted("run_shell_command"));
        assert!(role.is_tool_permitted("list_directory"));
        assert!(role.is_tool_permitted("read_file"));
        assert!(role.is_tool_permitted("grep_search"));
        assert!(role.is_tool_permitted("glob"));

        // Denied tools (like writing specification directly, only Planner/Analyst can)
        assert!(!role.is_tool_permitted("write_specification"));
        assert!(!role.is_tool_permitted("write_task_definition"));
    }
}
