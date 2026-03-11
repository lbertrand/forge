use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
};
use futures_util::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::io::AsyncBufReadExt;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

mod tools;

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<RwLock<HashMap<String, mpsc::Sender<Event>>>>,
    pub project_root: PathBuf,
    pub audit_log: Arc<forge_core::audit::AuditLog>,
    pub tool_call_count: Arc<std::sync::atomic::AtomicU32>,
}

impl AppState {
    pub fn new(project_root: PathBuf) -> Self {
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_dir)),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let project_root = forge_core::workspace::WorkspaceManager::find_forge_root();
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_dir)),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
struct MessageQuery {
    session_id: String,
}

#[derive(Deserialize, Serialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    id: serde_json::Value,
    method: String,
    params: serde_json::Value,
}

#[derive(Deserialize, Serialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: serde_json::Value,
    result: serde_json::Value,
}

async fn sse_handler(
    State(state): State<AppState>,
    Query(query): Query<MessageQuery>,
) -> Sse<impl Stream<Item = Result<Event, mpsc::error::SendError<Event>>>> {
    let (tx, rx) = mpsc::channel(100);
    state.sessions.write().unwrap().insert(query.session_id, tx);

    Sse::new(stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|event| (Ok(event), rx))
    }))
}

async fn messages_handler(
    State(state): State<AppState>,
    Query(query): Query<MessageQuery>,
    Json(request): Json<JsonRpcRequest>,
) -> StatusCode {
    let sessions = state.sessions.read().unwrap();
    if let Some(tx) = sessions.get(&query.session_id) {
        let tx = tx.clone();
        let project_root = state.project_root.clone();
        let audit_log = state.audit_log.clone();
        let tool_call_count = state.tool_call_count.clone();
        tokio::spawn(async move {
            let response =
                process_jsonrpc(request, &project_root, &audit_log, &tool_call_count).await;
            let event = Event::default()
                .event("message")
                .data(serde_json::to_string(&response).unwrap());
            let _ = tx.send(event).await;
        });
        StatusCode::ACCEPTED
    } else {
        StatusCode::NOT_FOUND
    }
}

async fn process_jsonrpc(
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
        tools::list_tools()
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
            let result = tools::call_tool(name, arguments, project_root).await;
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

pub async fn run_stdio<R: tokio::io::AsyncBufRead + Unpin>(
    reader: R,
    state: AppState,
) -> anyhow::Result<()> {
    let mut lines = reader.lines();
    while let Some(line) = lines.next_line().await? {
        if let Ok(request) = serde_json::from_str::<JsonRpcRequest>(&line) {
            let response = process_jsonrpc(
                request,
                &state.project_root,
                &state.audit_log,
                &state.tool_call_count,
            )
            .await;
            let response_json = serde_json::to_string(&response)?;
            println!("{}", response_json);
        }
    }
    Ok(())
}

pub async fn start() {
    let state = AppState::default();

    // Support both stdio and HTTP/SSE modes
    if std::env::args().any(|arg| arg == "--stdio") {
        let stdin = tokio::io::stdin();
        let reader = tokio::io::BufReader::new(stdin);
        if let Err(e) = run_stdio(reader, state).await {
            eprintln!("Error in stdio mode: {}", e);
        }
    } else {
        if let Err(e) = run_server("0.0.0.0:3000".to_string(), state).await {
            eprintln!("Server error: {}", e);
        }
    }
}

pub async fn run_server(addr: String, state: AppState) -> anyhow::Result<()> {
    let app = Router::new()
        .route("/sse", get(sse_handler))
        .route("/messages", post(messages_handler))
        .with_state(state);

    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[tokio::main]
async fn main() {
    start().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_mcp_tool_call_audit_trail() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_path.clone())),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        // Call a tool (even unknown) to trigger audit record
        let _ = state
            .audit_log
            .record("test", &serde_json::json!({}), &serde_json::json!({}), 0);

        // Verify audit log exists and contains record
        let log_path = forge_path.join(".runtime/audit/audit.log");
        assert!(log_path.exists());
    }

    #[tokio::test]
    async fn test_stdio_mode() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_path.clone())),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        // Initialize request
        let init_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };

        let response = process_jsonrpc(
            init_req,
            &state.project_root,
            &state.audit_log,
            &state.tool_call_count,
        )
        .await;
        assert_eq!(response.id, 1);
        assert_eq!(response.result["serverInfo"]["name"], "the-furnace");

        // Unknown method
        let unknown_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "unknown".to_string(),
            params: serde_json::json!({}),
        };
        let response = process_jsonrpc(
            unknown_req,
            &state.project_root,
            &state.audit_log,
            &state.tool_call_count,
        )
        .await;
        assert_eq!(response.id, 2);
        assert!(
            response.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Method not found")
        );
    }

    #[tokio::test]
    async fn test_app_state_default() {
        let state = AppState::default();
        assert!(state.project_root.exists());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_unknown() {
        let project_root = PathBuf::from(".");
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "unknown".to_string(),
            params: serde_json::json!({}),
        };
        let res = process_jsonrpc(
            req,
            &project_root,
            &audit_log,
            &std::sync::atomic::AtomicU32::new(0),
        )
        .await;
        assert!(
            res.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Method not found")
        );
    }

    #[tokio::test]
    async fn test_process_jsonrpc_list_tools() {
        let project_root = PathBuf::from(".");
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/list".to_string(),
            params: serde_json::json!({}),
        };

        let res = process_jsonrpc(req, &project_root, &audit_log, &tool_call_count).await;
        assert!(res.result["tools"].is_array());
    }

    #[tokio::test]
    async fn test_sse_and_messages_handlers() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_path.clone())),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        // 1. Trigger SSE handler to create session
        let query = MessageQuery { session_id: "test-session".to_string() };
        let _ = sse_handler(State(state.clone()), Query(query.clone())).await;
        
        {
            let sessions = state.sessions.read().unwrap();
            assert!(sessions.contains_key("test-session"));
        }

        // 2. Trigger messages handler
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };
        let status = messages_handler(State(state.clone()), Query(query), Json(req)).await;
        assert_eq!(status, StatusCode::ACCEPTED);

        // 3. Test non-existent session
        let query_missing = MessageQuery { session_id: "missing".to_string() };
        let req2 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };
        let status2 = messages_handler(State(state.clone()), Query(query_missing), Json(req2)).await;
        assert_eq!(status2, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_app_state_new() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let state = AppState::new(path.clone());
        assert_eq!(state.project_root, path);
    }

    #[tokio::test]
    async fn test_run_stdio_with_input() {
        let forge_dir = tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let state = AppState::new(project_root.clone());
        
        // Mock valid JSON-RPC input
        let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n";
        let reader = tokio::io::BufReader::new(input.as_bytes());

        let result = run_stdio(reader, state).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_tool_call() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let forge_path = path.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let audit_log = Arc::new(forge_core::audit::AuditLog::new(forge_path));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(0));

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "ears_validate",
                "arguments": { "text": "Ubiquitous: The system shall test." }
            }),
        };

        let res = process_jsonrpc(req, &path, &audit_log, &tool_call_count).await;
        assert!(!res.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_tool_call_invalid_args() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let forge_path = path.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let audit_log = Arc::new(forge_core::audit::AuditLog::new(forge_path));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(0));

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "ears_validate",
                "arguments": { "text": 123 } // Invalid type
            }),
        };

        let res = process_jsonrpc(req, &path, &audit_log, &tool_call_count).await;
        assert!(res.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_run_server_bail() {
        // Attempt to run server on an invalid address/port
        let state = AppState::new(PathBuf::from("."));
        let result = run_server("invalid-address".to_string(), state).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_run_stdio_logic() {
        let forge_dir = tempfile::tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(
                forge_dir.path().join("forge"),
            )),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n";
        let reader = tokio::io::BufReader::new(input.as_bytes());

        let result = run_stdio(reader, state).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_safety_valve_trigger() {
        let project_root = PathBuf::from(".");
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(50)); // Start at limit

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "ears_validate",
                "arguments": { "text": "Ubiquitous: The system shall test." }
            }),
        };

        let res = process_jsonrpc(req, &project_root, &audit_log, &tool_call_count).await;
        assert!(res.result["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Safety Valve Triggered"));
    }
}
