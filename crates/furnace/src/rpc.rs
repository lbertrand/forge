use crate::tool_manager;
use forge_core::pure::task_machine::role::AgentRole;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize, Serialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub method: String,
    pub params: serde_json::Value,
    pub global_id: Option<String>,
    pub requirement_id: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Deserialize, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
}

pub async fn process_jsonrpc(
    request: JsonRpcRequest,
    project_root: &Path,
    tool_call_count: &std::sync::atomic::AtomicU32,
    role: Option<AgentRole>,
    scope: Option<String>,
) -> JsonRpcResponse {
    let mut error = None;
    let mut result = None;

    if request.method == "initialize" {
        result = Some(serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {
                    "listChanged": true
                }
            },
            "serverInfo": {
                "name": "furnace",
                "version": "0.1.0"
            }
        }));
    } else if request.method == "tools/list" {
        // Reset the safety valve counter for each new agent discovery session
        tool_call_count.store(0, std::sync::atomic::Ordering::SeqCst);
        result = Some(tool_manager::list_tools(role));
    } else if request.method == "tools/call" {
        let count = tool_call_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if count >= 1000 {
            error = Some(JsonRpcError {
                code: -32000,
                message: "Safety Valve Triggered: Task pulse exceeded the limit of 1000 tool calls. Possible infinite loop detected.".to_string(),
            });
        } else {
            let name = request.params["name"].as_str().unwrap_or_default();
            let arguments = &request.params["arguments"];

            let start_time = std::time::Instant::now();
            let res = tool_manager::call_tool(name, arguments, project_root, role, scope).await;
            let duration = start_time.elapsed().as_millis() as u64;

            let global_id = request
                .global_id
                .clone()
                .or_else(|| std::env::var("FORGE_GLOBAL_ID").ok());
            let requirement_id = request
                .requirement_id
                .clone()
                .or_else(|| std::env::var("FORGE_REQUIREMENT_ID").ok());
            let caller = role.map(|r| r.to_string());

            let audit_log = forge_core::audit::AuditLog::new(project_root);
            
            let audit_res = if name == "read_audit_log" {
                serde_json::json!({"content": [{"type": "text", "text": "<OMITTED TO PREVENT RECURSIVE SNOWBALL>"}], "isError": res.get("isError").and_then(|v| v.as_bool()).unwrap_or(false)})
            } else {
                res.clone()
            };

            let _ = audit_log.record(
                name,
                arguments,
                &audit_res,
                duration,
                global_id,
                requirement_id,
                caller,
            );
            result = Some(res);
        }
    } else {
        error = Some(JsonRpcError {
            code: -32601,
            message: format!("Method not found: {}", request.method),
        });
    };

    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        id: request.id,
        result,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::audit::AuditLog;
    use std::sync::atomic::AtomicU32;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_process_jsonrpc_initialize() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(0);
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
            global_id: None,
            requirement_id: None,
        };
        let res = process_jsonrpc(req, temp.path(), &count, None, None).await;
        assert_eq!(res.result.unwrap()["serverInfo"]["name"], "furnace");
    }

    #[tokio::test]
    async fn test_process_jsonrpc_tools_list() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(0);
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/list".to_string(),
            params: serde_json::json!({}),
            global_id: None,
            requirement_id: None,
        };
        let res = process_jsonrpc(req, temp.path(), &count, None, None).await;
        assert!(res.result.unwrap()["tools"].is_array());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_safety_valve() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(1000); // At limit
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({"name": "test"}),
            global_id: None,
            requirement_id: None,
        };
        let res = process_jsonrpc(req, temp.path(), &count, None, None).await;
        assert!(res.error.unwrap().message.contains("Safety Valve"));
    }

    #[tokio::test]
    async fn test_process_jsonrpc_tools_call() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(0);

        // Setup a dummy manifest for the tool to read
        let manifest_dir = temp.path().join("forge/registry");
        std::fs::create_dir_all(&manifest_dir).unwrap();
        std::fs::write(
            manifest_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let global_id = "S0001-B001-T01".to_string();
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "read_manifest",
                "arguments": {}
            }),
            global_id: Some(global_id.clone()),
            requirement_id: Some("RE-01".to_string()),
        };
        let res = process_jsonrpc(req, temp.path(), &count, None, None).await;
        let result = res.result.unwrap();
        assert!(!result["isError"].as_bool().unwrap());
        assert!(result["content"][0]["text"].as_str().unwrap().contains("T"));

        // Verify audit entry has the global and requirement IDs in task-specific log
        let audit = AuditLog::new(temp.path());
        let task_log = audit.task_log_path(&global_id);
        assert!(task_log.exists());
        let content = std::fs::read_to_string(task_log).unwrap();
        let entry: forge_core::pure::audit::AuditEntry = serde_json::from_str(&content).unwrap();
        assert_eq!(entry.global_id, Some(global_id));
        assert_eq!(entry.requirement_id, Some("RE-01".to_string()));
    }

    #[tokio::test]
    async fn test_process_jsonrpc_tools_call_env_fallback() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(0);

        unsafe {
            std::env::set_var("FORGE_GLOBAL_ID", "ENV_G1");
            std::env::set_var("FORGE_REQUIREMENT_ID", "ENV_RE1");
            std::env::set_var("FORGE_AGENT_ROLE", "GOVERNOR");
        }

        // Setup a dummy manifest for the tool to read
        let manifest_dir = temp.path().join("forge/registry");
        std::fs::create_dir_all(&manifest_dir).unwrap();
        std::fs::write(
            manifest_dir.join("manifest.json"),
            r#"{"project":"T","version":"1","specifications":[]}"#,
        )
        .unwrap();

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "read_manifest",
                "arguments": {}
            }),
            global_id: None,
            requirement_id: None,
        };
        let res = process_jsonrpc(req, temp.path(), &count, Some(AgentRole::Governor), None).await;
        assert!(!res.result.unwrap()["isError"].as_bool().unwrap());

        // Verify audit entry has the IDs and caller from env
        let audit = AuditLog::new(temp.path());
        let task_log = audit.task_log_path("ENV_G1");
        assert!(task_log.exists());
        let content = std::fs::read_to_string(task_log).unwrap();
        let entry: forge_core::pure::audit::AuditEntry = serde_json::from_str(&content).unwrap();
        assert_eq!(entry.global_id, Some("ENV_G1".to_string()));
        assert_eq!(entry.requirement_id, Some("ENV_RE1".to_string()));
        assert_eq!(entry.caller, Some("GOVERNOR".to_string()));

        unsafe {
            std::env::remove_var("FORGE_GLOBAL_ID");
            std::env::remove_var("FORGE_REQUIREMENT_ID");
            std::env::remove_var("FORGE_AGENT_ROLE");
        }
    }

    #[tokio::test]
    async fn test_process_jsonrpc_unknown_method() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(0);

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "unknown_method".to_string(),
            params: serde_json::json!({}),
            global_id: None,
            requirement_id: None,
        };
        let res = process_jsonrpc(req, temp.path(), &count, None, None).await;
        assert!(res.error.is_some());
        assert_eq!(
            res.error.unwrap().message,
            "Method not found: unknown_method"
        );
    }

    #[tokio::test]
    async fn test_process_jsonrpc_role_denied() {
        let temp = tempdir().unwrap();
        let count = AtomicU32::new(0);

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "write_task",
                "arguments": {}
            }),
            global_id: None,
            requirement_id: None,
        };
        let res = process_jsonrpc(req, temp.path(), &count, Some(AgentRole::Smith), None).await;
        let result = res.result.unwrap();
        assert!(result["isError"].as_bool().unwrap());
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("ACCESS_DENIED")
        );
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Role SMITH")
        );
        assert!(
            result["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("write_task")
        );
    }
}
