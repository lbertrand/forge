#[cfg(test)]
mod tests {
    use crate::state::SessionMetadata;
    use crate::tools::registry::call_tool;
    use serde_json::json;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;
    use tempfile::tempdir;

    mod when_executing_industrial_merge {
        use super::*;

        #[test]
        fn should_advertise_industrial_merge_in_tool_registry() {
            use crate::tools::registry::list_tools;
            let tools = list_tools();
            let tools_array = tools["tools"].as_array().expect("tools should be an array");
            let has_industrial_merge = tools_array.iter().any(|t| t["name"] == "industrial_merge");
            assert!(
                has_industrial_merge,
                "industrial_merge should be advertised in list_tools()"
            );
        }

        #[tokio::test]
        async fn should_fail_when_task_is_missing_from_manifest() {
            let temp = tempdir().unwrap();
            let args = json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T99"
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
        async fn should_return_normal_error_when_specification_id_missing() {
            let temp = tempdir().unwrap();
            let args = json!({
                "global_id": "S0001-B001-T01"
            });
            let res = call_tool("industrial_merge", &args, temp.path(), None, None).await;
            assert!(res["isError"].as_bool().unwrap());
            assert!(
                res["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("Missing specification_id")
            );
        }
    }

    mod when_enforcing_rbac_policies {
        use super::*;

        #[tokio::test]
        async fn should_permit_execution_for_integrator_role() {
            let temp = tempdir().unwrap();
            let args = json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01"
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
        async fn should_deny_execution_for_smith_role() {
            let temp = tempdir().unwrap();
            let args = json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T01"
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
        async fn should_prevent_execution_on_tasks_outside_agent_scope() {
            let temp = tempdir().unwrap();
            let args = json!({
                "specification_id": "S0001",
                "blueprint_id": "B001",
                "task_id": "T02"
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
        }
    }
}
