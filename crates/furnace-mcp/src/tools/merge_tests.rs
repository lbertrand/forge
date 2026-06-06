#[cfg(test)]
mod tests {
    use crate::state::SessionMetadata;
    use crate::tools::registry::call_tool;
    use serde_json::json;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_industrial_merge_tool_found_but_task_missing() {
        let temp = tempdir().unwrap();
        let args = json!({
            "global_id": "S0001-B001-T99"
        });

        let res = call_tool("industrial_merge", &args, temp.path(), None, None).await;
        let res_str = serde_json::to_string(&res).unwrap();

        // It should not be "Unknown tool" or "Unknown registry tool"
        assert!(!res_str.contains("Unknown tool"));
        assert!(!res_str.contains("Unknown registry tool"));
        // It should fail because the manifest/task is missing
        assert!(res_str.contains("Error merging task S0001-B001-T99"));
    }

    #[tokio::test]
    async fn test_industrial_merge_rbac_integrator_permitted() {
        let temp = tempdir().unwrap();
        let args = json!({
            "global_id": "S0001-B001-T01"
        });
        let role = forge_core::pure::task_machine::role::AgentRole::Integrator;

        // Use crate::tool_manager::call_tool which handles RBAC
        let res = crate::tool_manager::call_tool(
            "industrial_merge",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role,
                scope: None,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();

        assert!(!res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_industrial_merge_rbac_smith_denied() {
        let temp = tempdir().unwrap();
        let args = json!({
            "global_id": "S0001-B001-T01"
        });
        let role = forge_core::pure::task_machine::role::AgentRole::Smith;

        let res = crate::tool_manager::call_tool(
            "industrial_merge",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role,
                scope: None,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();

        assert!(res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_industrial_merge_scope_violation() {
        let temp = tempdir().unwrap();
        let args = json!({
            "global_id": "S0001-B001-T02"
        });
        let role = forge_core::pure::task_machine::role::AgentRole::Integrator;
        let scope = Some("S0001-B001-T01".to_string());

        let res = crate::tool_manager::call_tool(
            "industrial_merge",
            &args,
            temp.path(),
            Some(SessionMetadata {
                role,
                scope,
                transition_call_count: Arc::new(AtomicU32::new(0)),
            }),
        )
        .await;
        let res_str = serde_json::to_string(&res).unwrap();

        assert!(res_str.contains("SCOPE_VIOLATION"));
        assert!(res_str.contains("Agent scoped to S0001-B001-T01 cannot modify S0001-B001-T02"));
    }

    #[test]
    fn test_industrial_merge_advertised() {
        use crate::tools::registry::list_tools;
        let tools = list_tools();
        let tools_array = tools["tools"].as_array().expect("tools should be an array");
        let has_industrial_merge = tools_array.iter().any(|t| t["name"] == "industrial_merge");
        assert!(
            has_industrial_merge,
            "industrial_merge should be advertised in list_tools()"
        );
    }
}
