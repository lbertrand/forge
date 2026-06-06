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
            "ACCESS_DENIED: Role {} is not permitted to use tool '{}'",
            role, name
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
        {
            if count >= 1 {
                return tools::tool_error(format!(
                    "ACCESS_DENIED: Role {:?} has already performed a transition in this pulse. Baton protocol violation. You MUST yield now.",
                    metadata.role
                ));
            }
            // Increment the counter for the transition
            metadata
                .transition_call_count
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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
            arguments["global_id"].as_str().map(|s| s.to_string())
        } else {
            let target_spec = arguments["specification_id"].as_str();
            let target_bp = arguments["blueprint_id"].as_str();
            let target_task = arguments["task_id"].as_str();

            if let (Some(ts), Some(tb), Some(tt)) = (target_spec, target_bp, target_task) {
                Some(format!("{}-{}-{}", ts, tb, tt))
            } else {
                None
            }
        };

        if let Some(target) = target_global_id
            && target != *scope
        {
            return tools::tool_error(format!(
                "SCOPE_VIOLATION: Agent scoped to {} cannot modify {}.",
                scope, target
            ));
        }
    }

    tools::call_tool(name, arguments, project_root, role, scope).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::SessionMetadata;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_call_tool_no_role() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({});
        // read_manifest is permitted for everyone if no role
        let res = call_tool("read_manifest", &args, temp.path(), None).await;
        // It might fail because files don't exist, but it shouldn't be ACCESS_DENIED
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(!res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_call_tool_with_role_permitted() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({});
        let res = call_tool(
            "read_task_definition",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Smith,
                scope: None,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(!res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_call_tool_with_role_denied() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({});
        let res = call_tool(
            "patch_manifest",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Smith,
                scope: None,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("ACCESS_DENIED"));
        assert!(res_str.contains("Role SMITH is not permitted to use tool 'patch_manifest'"));
    }

    #[tokio::test]
    async fn test_call_tool_scope_violation() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S0014",
            "blueprint_id": "B014",
            "task_id": "T09",
            "from_status": "READY",
            "to_status": "IN_PROGRESS",
            "role": "FOREMAN"
        });
        let scope = Some("S0003-B001-T07".to_string());
        let res = call_tool(
            "transition_task",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Planner,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("SCOPE_VIOLATION"));
        assert!(res_str.contains("Agent scoped to S0003-B001-T07 cannot modify S0014-B014-T09"));
    }

    #[tokio::test]
    async fn test_call_tool_scope_permitted() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S0003",
            "blueprint_id": "B001",
            "task_id": "T07"
        });
        let scope = Some("S0003-B001-T07".to_string());
        // Setup dummy file to avoid "File not found" error during call_tool
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0003/blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        std::fs::write(task_dir.join("T07.json"), "{}").unwrap();

        let res = call_tool(
            "read_task_definition",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Foreman,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(!res_str.contains("SCOPE_VIOLATION"));
    }

    #[tokio::test]
    async fn test_call_tool_governor_scope_bypass() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S0014",
            "blueprint_id": "B014",
            "task_id": "T09",
            "from_status": "READY",
            "to_status": "IN_PROGRESS"
        });
        let scope = Some("S0003-B001-T07".to_string());

        // Setup dummy file
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0014/blueprints/B014/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        std::fs::write(task_dir.join("T09.json"), "{\"status\":\"READY\"}").unwrap();

        let res = call_tool(
            "transition_task",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Governor,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(!res_str.contains("SCOPE_VIOLATION"));
    }

    #[tokio::test]
    async fn test_call_tool_transition_task_scope_violation() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S0014",
            "blueprint_id": "B014",
            "task_id": "T09",
            "from_status": "READY",
            "to_status": "IN_PROGRESS"
        });
        let scope = Some("S0003-B001-T07".to_string());

        let res = call_tool(
            "transition_task",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Foreman,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("SCOPE_VIOLATION"));
    }

    #[tokio::test]
    async fn test_call_tool_patch_pulse_scope_violation() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "global_id": "S0014-B014-T09",
            "patch": {"context": {"failure_count": 1}}
        });
        let scope = Some("S0003-B001-T07".to_string());

        let res = call_tool(
            "patch_pulse",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Smith,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("SCOPE_VIOLATION"));
    }

    #[tokio::test]
    async fn test_call_tool_append_finding_scope_violation() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "global_id": "S0014-B014-T09",
            "agent": "INSPECTOR",
            "type": "CHECKPOINT",
            "details": "test"
        });
        let scope = Some("S0003-B001-T07".to_string());

        let res = call_tool(
            "append_finding",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Inspector,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("SCOPE_VIOLATION"));
    }

    #[tokio::test]
    async fn test_call_tool_patch_crisis_scope_violation() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "global_id": "S0014-B014-T09",
            "patch": {"status": "STUCK"}
        });
        let scope = Some("S0003-B001-T07".to_string());

        let res = call_tool(
            "patch_crisis",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Foreman,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(
            res_str.contains("SCOPE_VIOLATION"),
            "patch_crisis should be scope-gated"
        );
    }

    #[tokio::test]
    async fn test_call_tool_write_task_role_restriction() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "task": {"id": "T1"}
        });

        // Smith should be denied
        let res = call_tool(
            "write_task_definition",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Smith,
                scope: None,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_call_tool_patch_task_role_restriction() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S1",
            "blueprint_id": "B1",
            "task_id": "T1",
            "patch": {"title": "New"}
        });

        // Foreman should be denied
        let res = call_tool(
            "patch_task",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Foreman,
                scope: None,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_call_tool_write_task_scope_permitted_for_planner() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S0014",
            "blueprint_id": "B014",
            "task_id": "T09",
            "task": {"id": "T09"}
        });
        let scope = Some("S0003-B001-T07".to_string());

        let res = call_tool(
            "write_task_definition",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role: AgentRole::Planner,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(!res_str.contains("SCOPE_VIOLATION"));
    }

    #[tokio::test]
    async fn test_call_tool_transition_limit() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({
            "specification_id": "S0003",
            "blueprint_id": "B001",
            "task_id": "T07",
            "from_status": "READY",
            "to_status": "IN_PROGRESS"
        });

        // Setup dummy file
        let task_dir = temp
            .path()
            .join("forge/registry/specifications/S0003/blueprints/B001/tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        std::fs::write(task_dir.join("T07.json"), "{\"status\":\"READY\"}").unwrap();

        let metadata = SessionMetadata {
            role: AgentRole::Foreman,
            scope: Some("S0003-B001-T07".to_string()),
            transition_call_count: Arc::new(AtomicU32::new(0)),
        };

        // First call should succeed (it will fail on actual tool logic but not on RBAC)
        let res1 = call_tool(
            "transition_task",
            &args,
            temp.path(),
            Some(metadata.clone()),
        )
        .await;
        let res1_str = serde_json::to_string(&res1).unwrap();
        assert!(!res1_str.contains("ACCESS_DENIED"));

        // Second call should fail with ACCESS_DENIED due to transition limit
        let res2 = call_tool(
            "transition_task",
            &args,
            temp.path(),
            Some(metadata.clone()),
        )
        .await;
        let res2_str = serde_json::to_string(&res2).unwrap();
        assert!(res2_str.contains("ACCESS_DENIED"));
        assert!(res2_str.contains("has already performed a transition in this pulse"));

        // Third call to a non-transition mutating tool should also fail due to post-transition lock
        let args_finding = serde_json::json!({
            "global_id": "S0003-B001-T07",
            "type": "VERDICT",
            "verdict": "PASS",
            "details": "Test finding"
        });
        let res3 = call_tool("append_finding", &args_finding, temp.path(), Some(metadata)).await;
        let res3_str = serde_json::to_string(&res3).unwrap();
        assert!(res3_str.contains("ACCESS_DENIED"));
        assert!(res3_str.contains("has already passed the baton"));
        assert!(res3_str.contains("READ-ONLY state"));
    }

    #[test]
    fn test_list_tools_filtering() {
        // No role: all tools
        let all_tools = list_tools(None);
        let all_count = all_tools["tools"].as_array().unwrap().len();

        // Smith role: should be fewer
        let smith_tools = list_tools(Some(AgentRole::Smith));
        let smith_count = smith_tools["tools"].as_array().unwrap().len();

        assert!(smith_count < all_count);

        // Verify patch_manifest is NOT in Smith's list
        let has_patch_manifest = smith_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "patch_manifest");
        assert!(!has_patch_manifest);

        // Verify read_task_definition IS in Smith's list
        let has_read_task = smith_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "read_task_definition");
        assert!(has_read_task);
    }
}
