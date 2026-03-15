use crate::tool_manager;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize, Serialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub method: String,
    pub params: serde_json::Value,
}

#[derive(Deserialize, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub result: serde_json::Value,
}

pub async fn process_jsonrpc(
    request: JsonRpcRequest,
    project_root: &Path,
    audit_log: &forge_core::audit::AuditLog,
    tool_call_count: &std::sync::atomic::AtomicU32,
) -> JsonRpcResponse {
    let result = if request.method == "initialize" {
        serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {
                    "listChanged": true
                }
            },
            "serverInfo": {
                "name": "the-furnace",
                "version": "0.1.0"
            }
        })
    } else if request.method == "tools/list" {
        tool_manager::list_tools()
    } else if request.method == "tools/call" {
        let count = tool_call_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if count >= 50 {
            serde_json::json!({
                "error": {
                    "code": -32000,
                    "message": format!("Safety Valve Triggered: Task pulse exceeded the limit of 50 tool calls. Possible infinite loop detected.")
                }
            })
        } else {
            let name = request.params["name"].as_str().unwrap_or_default();
            let arguments = &request.params["arguments"];

            let start_time = std::time::Instant::now();
            let result = tool_manager::call_tool(name, arguments, project_root).await;
            let duration = start_time.elapsed().as_millis() as u64;

            let _ = audit_log.record(name, arguments, &result, duration);
            result
        }
    } else {
        serde_json::json!({
            "error": {
                "code": -32601,
                "message": format!("Method not found: {}", request.method)
            }
        })
    };

    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        id: request.id,
        result,
    }
}
