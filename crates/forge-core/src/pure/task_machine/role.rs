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
        write!(f, "{s}")
    }
}

impl std::str::FromStr for AgentRole {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "FOREMAN" => Ok(AgentRole::Foreman),
            "SMITH" => Ok(AgentRole::Smith),
            "INSPECTOR" => Ok(AgentRole::Inspector),
            "AUDITOR" => Ok(AgentRole::Auditor),
            "ANALYST" => Ok(AgentRole::Analyst),
            "PLANNER" => Ok(AgentRole::Planner),
            "CHIEF" => Ok(AgentRole::Chief),
            "GOVERNOR" => Ok(AgentRole::Governor),
            "INTEGRATOR" => Ok(AgentRole::Integrator),
            _ => Err(format!("Unknown agent role: {s}")),
        }
    }
}

impl AgentRole {
    #[must_use]
    pub fn is_tool_permitted(&self, name: &str) -> bool {
        // Universal Read Access for Task Artifacts
        if matches!(
            name,
            "read_task_definition"
                | "read_pulse"
                | "read_findings"
                | "read_specification"
                | "read_blueprint"
                | "read_manifest"
                | "read_gates"
                | "read_crisis"
                | "read_audit_log"
                | "list_directory"
                | "read_file"
                | "grep_search"
                | "glob"
        ) {
            return true;
        }

        match self {
            AgentRole::Integrator => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "patch_manifest"
                    | "add_worktree"
                    | "remove_worktree"
                    | "prune_worktree"
                    | "sanitize"
                    | "run_shell_command"
                    | "append_finding"
                    | "append_audit"
                    | "patch_crisis"
                    | "run_quality_gates"
                    | "industrial_merge"
            ),
            AgentRole::Smith => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "append_finding"
                    | "append_audit"
                    | "patch_crisis"
                    | "run_shell_command"
                    | "verify_ears"
                    | "verify_bdd"
                    | "verify_coverage"
                    | "verify_mutation"
                    | "verify_purity"
                    | "verify_modularity"
                    | "verify_module_health"
                    | "run_quality_gates"
            ),
            AgentRole::Inspector | AgentRole::Auditor => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "append_finding"
                    | "append_audit"
                    | "patch_crisis"
                    | "verify_ears"
                    | "verify_bdd"
                    | "verify_coverage"
                    | "verify_mutation"
                    | "verify_purity"
                    | "verify_modularity"
                    | "verify_module_health"
                    | "run_quality_gates"
            ),
            AgentRole::Foreman => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "append_finding"
                    | "append_audit"
                    | "add_worktree"
                    | "remove_worktree"
                    | "prune_worktree"
                    | "sanitize"
                    | "write_crisis"
                    | "patch_crisis"
                    | "run_shell_command"
            ),
            AgentRole::Chief => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "append_finding"
                    | "append_audit"
                    | "patch_crisis"
                    | "prune_worktree"
                    | "run_shell_command"
                    | "run_quality_gates"
            ),
            AgentRole::Planner => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "transition_task"
                    | "write_task_definition"
                    | "write_blueprint"
                    | "write_specification"
                    | "patch_manifest"
                    | "append_audit"
                    | "verify_ears"
                    | "verify_bdd"
                    | "patch_crisis"
                    | "run_shell_command"
            ),
            AgentRole::Analyst => matches!(
                name,
                "patch_pulse"
                    | "transition_pulse_phase"
                    | "write_specification"
                    | "patch_manifest"
                    | "verify_ears"
                    | "verify_bdd"
                    | "patch_crisis"
                    | "run_shell_command"
            ),
            AgentRole::Governor => matches!(
                name,
                "patch_manifest"
                    | "transition_task"
                    | "write_pulse"
                    | "patch_pulse"
                    | "transition_pulse_phase"
                    | "run_shell_command"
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

    mod when_checking_agent_role_permissions {
        use super::*;

        #[test]
        fn should_grant_correct_permissions_for_smith_role() {
            let role = AgentRole::Smith;

            // Permitted
            assert!(role.is_tool_permitted("read_task_definition"));
            assert!(role.is_tool_permitted("read_pulse"));
            assert!(role.is_tool_permitted("patch_pulse"));
            assert!(role.is_tool_permitted("read_specification"));
            assert!(role.is_tool_permitted("read_blueprint"));
            assert!(role.is_tool_permitted("append_audit"));
            assert!(role.is_tool_permitted("read_manifest"));
            assert!(role.is_tool_permitted("read_findings"));

            // Common tools
            assert!(role.is_tool_permitted("list_directory"));
            assert!(role.is_tool_permitted("read_file"));
            assert!(role.is_tool_permitted("verify_ears"));
            assert!(role.is_tool_permitted("run_quality_gates"));
            assert!(role.is_tool_permitted("read_gates"));
            assert!(role.is_tool_permitted("patch_crisis"));

            // Denied
            assert!(!role.is_tool_permitted("write_manifest"));
            assert!(!role.is_tool_permitted("write_task_definition"));

            assert!(!role.is_tool_permitted("transition_task"));
            assert!(role.is_tool_permitted("append_finding"));
            assert!(!role.is_tool_permitted("add_worktree"));
        }

        #[test]
        fn should_grant_correct_permissions_for_foreman_role() {
            let role = AgentRole::Foreman;

            // Permitted
            assert!(role.is_tool_permitted("read_task_definition"));
            assert!(role.is_tool_permitted("transition_task"));
            assert!(role.is_tool_permitted("append_finding"));
            assert!(role.is_tool_permitted("append_audit"));
            assert!(role.is_tool_permitted("add_worktree"));
            assert!(role.is_tool_permitted("prune_worktree"));
            assert!(role.is_tool_permitted("write_crisis"));
            assert!(role.is_tool_permitted("patch_crisis"));
            assert!(role.is_tool_permitted("read_audit_log"));
            assert!(role.is_tool_permitted("read_manifest"));
            assert!(role.is_tool_permitted("read_findings"));

            // Denied
            assert!(!role.is_tool_permitted("sync_facility"));
            assert!(!role.is_tool_permitted("patch_manifest"));
            assert!(!role.is_tool_permitted("write_manifest"));
            assert!(!role.is_tool_permitted("write_task_definition"));

            assert!(!role.is_tool_permitted("write_specification"));
        }

        #[test]
        fn should_grant_correct_permissions_for_governor_role() {
            let role = AgentRole::Governor;

            // Permitted
            assert!(role.is_tool_permitted("read_manifest"));
            assert!(role.is_tool_permitted("patch_manifest"));
            assert!(role.is_tool_permitted("transition_task"));
            assert!(role.is_tool_permitted("read_task_definition"));
            assert!(role.is_tool_permitted("add_worktree"));
            assert!(role.is_tool_permitted("write_crisis"));
            assert!(role.is_tool_permitted("patch_crisis"));
            assert!(role.is_tool_permitted("read_findings"));

            // Common
            assert!(role.is_tool_permitted("read_pulse"));
            assert!(role.is_tool_permitted("read_crisis"));

            // Denied
            assert!(!role.is_tool_permitted("write_task_definition"));
            assert!(!role.is_tool_permitted("write_specification"));
            assert!(!role.is_tool_permitted("append_finding"));
        }

        #[test]
        fn should_grant_correct_permissions_for_planner_role() {
            let role = AgentRole::Planner;

            // Permitted
            assert!(role.is_tool_permitted("write_task_definition"));

            assert!(role.is_tool_permitted("write_blueprint"));
            assert!(role.is_tool_permitted("write_specification"));
            assert!(role.is_tool_permitted("patch_manifest"));
            assert!(role.is_tool_permitted("read_manifest"));
            assert!(role.is_tool_permitted("read_findings"));
            assert!(role.is_tool_permitted("verify_ears"));
            assert!(role.is_tool_permitted("verify_bdd"));
            assert!(role.is_tool_permitted("patch_crisis"));
            assert!(role.is_tool_permitted("transition_task"));

            // Denied
            assert!(!role.is_tool_permitted("append_finding"));
            assert!(!role.is_tool_permitted("add_worktree"));
        }

        #[test]
        fn should_grant_correct_permissions_for_analyst_role() {
            let role = AgentRole::Analyst;

            // Permitted
            assert!(role.is_tool_permitted("write_specification"));
            assert!(role.is_tool_permitted("patch_manifest"));
            assert!(role.is_tool_permitted("read_specification"));
            assert!(role.is_tool_permitted("read_manifest"));
            assert!(role.is_tool_permitted("read_findings"));
            assert!(role.is_tool_permitted("verify_ears"));
            assert!(role.is_tool_permitted("verify_bdd"));
            assert!(role.is_tool_permitted("patch_crisis"));

            // Denied
            assert!(!role.is_tool_permitted("write_task_definition"));
            assert!(!role.is_tool_permitted("transition_task"));
        }

        #[test]
        fn should_grant_correct_permissions_for_chief_role() {
            let role = AgentRole::Chief;

            // Permitted
            assert!(role.is_tool_permitted("read_task_definition"));
            assert!(role.is_tool_permitted("transition_task"));
            assert!(role.is_tool_permitted("append_finding"));
            assert!(role.is_tool_permitted("append_audit"));
            assert!(role.is_tool_permitted("patch_crisis"));
            assert!(role.is_tool_permitted("prune_worktree"));
            assert!(role.is_tool_permitted("read_manifest"));
            assert!(role.is_tool_permitted("read_findings"));

            // Denied
            assert!(!role.is_tool_permitted("patch_manifest"));
            assert!(!role.is_tool_permitted("write_manifest"));
            assert!(!role.is_tool_permitted("write_task_definition"));

            assert!(!role.is_tool_permitted("write_specification"));
        }

        #[test]
        fn should_grant_correct_permissions_for_inspector_and_auditor_roles() {
            for role in [AgentRole::Inspector, AgentRole::Auditor] {
                // Permitted
                assert!(role.is_tool_permitted("read_task_definition"));
                assert!(role.is_tool_permitted("append_finding"));
                assert!(role.is_tool_permitted("append_audit"));
                assert!(role.is_tool_permitted("patch_pulse"));
                assert!(role.is_tool_permitted("read_gates"));
                assert!(role.is_tool_permitted("run_quality_gates"));
                assert!(role.is_tool_permitted("patch_crisis"));
                assert!(role.is_tool_permitted("read_crisis"));
                assert!(role.is_tool_permitted("read_audit_log"));
                assert!(role.is_tool_permitted("list_directory"));
                assert!(role.is_tool_permitted("read_manifest"));
                assert!(role.is_tool_permitted("read_findings"));
                assert!(role.is_tool_permitted("read_file"));
                assert!(role.is_tool_permitted("grep_search"));
                assert!(role.is_tool_permitted("glob"));

                // Denied
                assert!(!role.is_tool_permitted("write_manifest"));
                assert!(!role.is_tool_permitted("write_task_definition"));

                assert!(!role.is_tool_permitted("transition_task"));
                assert!(!role.is_tool_permitted("run_shell_command"));
            }
        }

        #[test]
        fn should_grant_correct_permissions_for_integrator_role() {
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
}
