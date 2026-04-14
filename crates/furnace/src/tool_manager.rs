use crate::tools;
use forge_core::pure::task_machine::role::AgentRole;

use std::path::Path;

pub fn list_tools(role: Option<AgentRole>) -> serde_json::Value {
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
    role: Option<AgentRole>,
) -> serde_json::Value {
    if let Some(role) = role {
        if !role.is_tool_permitted(name) {
            return tools::tool_error(format!(
                "ACCESS_DENIED: Role {} is not permitted to call {}.",
                role, name
            ));
        }
    }

    tools::call_tool(name, arguments, project_root).await
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let res = call_tool("read_task", &args, temp.path(), Some(AgentRole::Smith)).await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(!res_str.contains("ACCESS_DENIED"));
    }

    #[tokio::test]
    async fn test_call_tool_with_role_denied() {
        let temp = tempdir().unwrap();
        let args = serde_json::json!({});
        let res = call_tool("write_manifest", &args, temp.path(), Some(AgentRole::Smith)).await;
        let res_str = serde_json::to_string(&res).unwrap();
        assert!(res_str.contains("ACCESS_DENIED"));
        assert!(res_str.contains("Role SMITH is not permitted to call write_manifest"));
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
        
        // Verify write_manifest is NOT in Smith's list
        let has_write_manifest = smith_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "write_manifest");
        assert!(!has_write_manifest);

        // Verify read_task IS in Smith's list
        let has_read_task = smith_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "read_task");
        assert!(has_read_task);
    }
}
