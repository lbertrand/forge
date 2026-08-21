use crate::tool_manager;
use forge_core::pure::task_machine::role::AgentRole;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize, Serialize, Debug)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub method: String,
    pub params: serde_json::Value,
}

pub fn resolve_role_and_scope(
    _request: &JsonRpcRequest,
    headers: Option<&axum::http::HeaderMap>,
    query: Option<&std::collections::HashMap<String, String>>,
    fallback_role: Option<AgentRole>,
    fallback_scope: Option<String>,
) -> (Option<AgentRole>, Option<String>) {
    // 1. Resolve Role
    let mut resolved_role = None;

    // Check headers
    if let Some(headers) = headers {
        for header_key in &[
            "x-forge-agent-role",
            "forge-agent-role",
            "role",
            "x-agent-role",
        ] {
            if let Some(role) = headers
                .get(*header_key)
                .and_then(|v| v.to_str().ok())
                .and_then(crate::state::parse_role)
            {
                resolved_role = Some(role);
                break;
            }
        }
    }

    // Check query params
    if let (None, Some(query)) = (resolved_role.as_ref(), query) {
        for query_key in &["role", "agent_role", "agentRole"] {
            if let Some(role) = query
                .get(*query_key)
                .and_then(|s| crate::state::parse_role(s))
            {
                resolved_role = Some(role);
                break;
            }
        }
    }

    // Fallback
    if resolved_role.is_none() {
        resolved_role = fallback_role;
    }

    // 2. Resolve Scope
    let mut resolved_scope = None;

    // Check headers
    if let Some(headers) = headers {
        for header_key in &[
            "x-forge-task-scope",
            "forge-task-scope",
            "x-forge-global-id",
            "forge-global-id",
            "scope",
            "global-id",
        ] {
            if let Some(val) = headers.get(*header_key).and_then(|v| v.to_str().ok()) {
                resolved_scope = Some(val.to_string());
                break;
            }
        }
    }

    // Check query params
    if let (None, Some(query)) = (resolved_scope.as_ref(), query) {
        for query_key in &["scope", "global_id", "global-id", "globalId"] {
            if let Some(val) = query.get(*query_key) {
                resolved_scope = Some(val.clone());
                break;
            }
        }
    }

    // Fallback
    if resolved_scope.is_none() {
        resolved_scope = fallback_scope;
    }

    (resolved_role, resolved_scope)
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
    metadata: Option<crate::state::SessionMetadata>,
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
                "version": env!("CARGO_PKG_VERSION")
            }
        }));
    } else if request.method == "tools/list" {
        // Reset the safety valve counter for each new agent discovery session
        tool_call_count.store(0, std::sync::atomic::Ordering::SeqCst);
        result = Some(tool_manager::list_tools(metadata.as_ref().map(|m| m.role)));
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
            let res =
                tool_manager::call_tool(name, arguments, project_root, metadata.clone()).await;
            let duration = start_time.elapsed().as_millis() as u64;

            let global_id = metadata.as_ref().and_then(|m| m.scope.clone());
            let caller = metadata.as_ref().map(|m| m.role.to_string());

            let audit_log = forge_core::audit::AuditLog::new(project_root);

            let audit_res = if name == "read_audit_log" {
                serde_json::json!({"content": [{"type": "text", "text": "<OMITTED TO PREVENT RECURSIVE SNOWBALL>"}], "isError": res.get("isError").and_then(serde_json::Value::as_bool).unwrap_or(false)})
            } else {
                res.clone()
            };

            let _ = audit_log.record(name, arguments, &audit_res, duration, global_id, caller);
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
