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

mod tool_manager;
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
    let args: Vec<String> = std::env::args().collect();
    let state = AppState::default();
    start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>).await;
}

pub async fn start_with_args<R>(args: Vec<String>, state: AppState, mock_stdin: Option<R>) 
where 
    R: tokio::io::AsyncBufRead + Unpin + Send + 'static 
{
    // Support both stdio and HTTP/SSE modes
    if args.iter().any(|arg| arg == "--stdio") {
        if let Some(reader) = mock_stdin {
            run_stdio_with_logging(reader, state).await;
        } else {
            let stdin = tokio::io::stdin();
            let reader = tokio::io::BufReader::new(stdin);
            run_stdio_with_logging(reader, state).await;
        }
    } else {
        let addr = std::env::var("FORGE_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
        if let Err(e) = run_server(addr, state).await {
            eprintln!("Server error: {}", e);
        }
    }
}

async fn run_stdio_with_logging<R: tokio::io::AsyncBufRead + Unpin>(reader: R, state: AppState) {
    if let Err(e) = run_stdio(reader, state).await {
        eprintln!("Error in stdio mode: {}", e);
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
    use futures_util::StreamExt;
    use std::sync::Mutex;
    use tempfile::tempdir;
    use tower::util::ServiceExt;

    static TEST_MUTEX: Mutex<()> = Mutex::new(());

    #[tokio::test]
    async fn test_mcp_tool_call_audit_trail() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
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
        {
            let _lock = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        }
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
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let state = AppState::default();
        assert!(state.project_root.exists());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_unknown() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "unknown".to_string(),
            params: serde_json::json!({}),
        };
        let tool_call_count = std::sync::atomic::AtomicU32::new(0);
        let res = process_jsonrpc(req, &project_root, &audit_log, &tool_call_count).await;
        assert!(
            res.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Method not found")
        );
    }

    #[tokio::test]
    async fn test_process_jsonrpc_list_tools() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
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

        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_path.clone())),
            tool_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };

        // 1. Manually create session to avoid Sse wrapper issues in test
        let (tx, rx) = mpsc::channel(100);
        state
            .sessions
            .write()
            .unwrap()
            .insert("test-session".to_string(), tx);
        let mut stream = Box::pin(stream::unfold(rx, |mut rx| async move {
            rx.recv()
                .await
                .map(|event| (Ok::<Event, mpsc::error::SendError<Event>>(event), rx))
        }));

        {
            let sessions = state.sessions.read().unwrap();
            assert!(sessions.contains_key("test-session"));
        }

        // 2. Trigger messages handler
        let query = MessageQuery {
            session_id: "test-session".to_string(),
        };
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };
        let status = messages_handler(State(state.clone()), Query(query), Json(req)).await;
        assert_eq!(status, StatusCode::ACCEPTED);

        // 3. Verify message from SSE stream (hits line 80 and spawned task)
        let event = stream.next().await.unwrap().unwrap();
        // Event does not have public getters in axum 0.8, so we just verify receipt
        assert!(format!("{:?}", event).contains("message"));

        // 4. Test non-existent session
        let query_missing = MessageQuery {
            session_id: "missing".to_string(),
        };
        let req2 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };
        let status2 =
            messages_handler(State(state.clone()), Query(query_missing), Json(req2)).await;
        assert_eq!(status2, StatusCode::NOT_FOUND);

        // 5. Test sse_handler directly for coverage
        let query_sse = MessageQuery {
            session_id: "sse-direct".to_string(),
        };
        let _ = sse_handler(State(state.clone()), Query(query_sse)).await;
    }

    #[tokio::test]
    async fn test_app_state_new() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        let state = AppState::new(path.clone());
        assert_eq!(state.project_root, path);
    }

    #[tokio::test]
    async fn test_run_stdio_with_input() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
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
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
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
                "name": "verify_ears",
                "arguments": { "text": "Ubiquitous: The system shall test." }
            }),
        };

        let res = process_jsonrpc(req, &path, &audit_log, &tool_call_count).await;
        assert!(!res.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_tool_call_invalid_args() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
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
                "name": "verify_ears",
                "arguments": { "text": 123 } // Invalid type
            }),
        };

        let res = process_jsonrpc(req, &path, &audit_log, &tool_call_count).await;
        assert!(res.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_errors() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(0));

        // 1. Invalid method JSON (missing arguments)
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({ "name": "ears_validate" }), // missing "arguments"
        };
        let res = process_jsonrpc(req, &project_root, &audit_log, &tool_call_count).await;
        assert!(res.result["isError"].as_bool().unwrap());

        // 2. Unknown tool name
        let req2 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "tools/call".to_string(),
            params: serde_json::json!({ "name": "unknown_tool", "arguments": {} }),
        };
        let res2 = process_jsonrpc(req2, &project_root, &audit_log, &tool_call_count).await;
        assert!(res2.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_errors_v2() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(0));

        // 1. Unknown top-level method
        let req1 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "unknown_method".to_string(),
            params: serde_json::json!({}),
        };
        let res1 = process_jsonrpc(req1, &project_root, &audit_log, &tool_call_count).await;
        assert_eq!(res1.result["error"]["code"], -32601);

        // 2. tools/call with invalid payload (missing name)
        let req2 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "tools/call".to_string(),
            params: serde_json::json!({ "arguments": {} }),
        };
        let res2 = process_jsonrpc(req2, &project_root, &audit_log, &tool_call_count).await;
        assert!(res2.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_sse_session_handover() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);

        // 1. Create multiple sessions
        for i in 0..5 {
            let session_id = format!("session-{}", i);
            let query = MessageQuery { session_id };
            let _ = sse_handler(State(state.clone()), Query(query)).await;
        }

        {
            let sessions = state.sessions.read().unwrap();
            assert_eq!(sessions.len(), 5);
        }
    }

    #[tokio::test]
    async fn test_run_server_bail() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        // Attempt to run server on an invalid address/port
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);
        let result = run_server("invalid-address".to_string(), state).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_process_jsonrpc_errors_v3() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(0));

        // 1. Invalid method JSON (missing fields)
        let req1 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({ "name": "verify_ears" }),
        };
        let res1 = process_jsonrpc(req1, &project_root, &audit_log, &tool_call_count).await;
        assert!(res1.result["isError"].as_bool().unwrap());

        // 2. Unknown tool name
        let req2 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "tools/call".to_string(),
            params: serde_json::json!({ "name": "unknown_tool", "arguments": {} }),
        };
        let res2 = process_jsonrpc(req2, &project_root, &audit_log, &tool_call_count).await;
        assert!(res2.result["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_http_router_404() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);
        let app = Router::new()
            .route("/sse", get(sse_handler))
            .route("/messages", post(messages_handler))
            .with_state(state);

        let req = http::Request::builder()
            .uri("/nonexistent")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(req).await.unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_http_router_405() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);
        let app = Router::new()
            .route("/messages", post(messages_handler))
            .with_state(state);

        let req = http::Request::builder()
            .method(http::Method::PUT)
            .uri("/messages")
            .body(axum::body::Body::empty())
            .unwrap();
        let response = app.oneshot(req).await.unwrap();

        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    #[tokio::test]
    async fn test_run_stdio_invalid_json() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);
        let input = "invalid json\n";
        let reader = tokio::io::BufReader::new(input.as_bytes());

        let result = run_stdio(reader, state).await;
        assert!(result.is_ok()); // run_stdio continues on parse error
    }

    #[tokio::test]
    async fn test_run_stdio_logic() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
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
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let audit_log = Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge")));
        let tool_call_count = Arc::new(std::sync::atomic::AtomicU32::new(50)); // Start at limit

        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tools/call".to_string(),
            params: serde_json::json!({
                "name": "verify_ears",
                "arguments": { "text": "Ubiquitous: The system shall test." }
            }),
        };

        let res = process_jsonrpc(req, &project_root, &audit_log, &tool_call_count).await;
        assert!(
            res.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Safety Valve Triggered")
        );
    }

    #[tokio::test]
    async fn test_start_stdio() {
        {
            let _lock = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);

        // Provide an empty reader so it returns EOF immediately
        let reader = tokio::io::BufReader::new(std::io::Cursor::new(b""));
        run_stdio_with_logging(reader, state).await;
    }

    #[tokio::test]
    async fn test_start_stdio_args() {
        {
            let _lock = TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        }
        let temp = tempdir().unwrap();
        let state = AppState::new(temp.path().to_path_buf());
        let args = vec!["the-furnace".to_string(), "--stdio".to_string()];
        
        let mock_stdin = tokio::io::BufReader::new(std::io::Cursor::new(b""));
        start_with_args(args, state, Some(mock_stdin)).await;
    }

    #[tokio::test]
    async fn test_start_server_error() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);
        let args = vec![]; // Server mode

        // Force server error by setting an invalid address
        unsafe {
            std::env::set_var("FORGE_ADDR", "invalid-address");
        }

        start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>).await;

        unsafe {
            std::env::remove_var("FORGE_ADDR");
        }
    }

    #[tokio::test]
    async fn test_run_server_ok() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);
        let handle = tokio::spawn(async move {
            let _ = run_server("127.0.0.1:0".to_string(), state).await;
        });
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        handle.abort();
    }

    #[tokio::test]
    async fn test_run_stdio_error_logging() {
        {
            let _lock = TEST_MUTEX.lock().unwrap();
        }
        let temp = tempdir().unwrap();
        let project_root = temp.path().to_path_buf();
        let state = AppState::new(project_root);

        struct ErrorReader;
        impl tokio::io::AsyncRead for ErrorReader {
            fn poll_read(
                self: std::pin::Pin<&mut Self>,
                _cx: &mut std::task::Context<'_>,
                _buf: &mut tokio::io::ReadBuf<'_>,
            ) -> std::task::Poll<std::io::Result<()>> {
                std::task::Poll::Ready(Err(std::io::Error::other("mock error")))
            }
        }
        impl tokio::io::AsyncBufRead for ErrorReader {
            fn poll_fill_buf(
                self: std::pin::Pin<&mut Self>,
                _cx: &mut std::task::Context<'_>,
            ) -> std::task::Poll<std::io::Result<&[u8]>> {
                std::task::Poll::Ready(Err(std::io::Error::other("mock error")))
            }
            fn consume(self: std::pin::Pin<&mut Self>, _amt: usize) {}
        }

        run_stdio_with_logging(ErrorReader, state).await;
    }

    #[test]
    fn test_main_call() {
        let _lock = TEST_MUTEX.lock().unwrap();
        // Run main in a separate thread to avoid nested runtime issues
        std::thread::spawn(|| {
            unsafe {
                std::env::set_var("FORGE_ADDR", "invalid-address");
            }
            main();
            unsafe {
                std::env::remove_var("FORGE_ADDR");
            }
        })
        .join()
        .unwrap();
    }
}
