use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
};
use futures_util::stream::{self, Stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

mod tools;

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<RwLock<HashMap<String, mpsc::Sender<Event>>>>,
    pub project_root: PathBuf,
    pub audit_log: Arc<forge_core::audit::AuditLog>,
    pub tool_call_count: Arc<std::sync::atomic::AtomicU32>,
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

#[derive(Deserialize)]
pub struct MessageQuery {
    #[serde(rename = "sessionId")]
    pub session_id: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub method: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub result: serde_json::Value,
}

pub async fn run_server(listener: TcpListener, state: AppState) {
    let app = Router::new()
        .route("/sse", get(sse_handler))
        .route("/messages", post(messages_handler))
        .route("/health", get(health_handler))
        .with_state(state);
    axum::serve(listener, app).await.unwrap();
}

pub async fn health_handler() -> &'static str {
    "OK"
}

pub async fn sse_handler(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let session_id = Uuid::new_v4().to_string();
    let (tx, rx) = mpsc::channel(100);

    state
        .sessions
        .write()
        .unwrap()
        .insert(session_id.clone(), tx.clone());

    let endpoint_url = format!("/messages?sessionId={}", session_id);
    let initial_event = Event::default().event("endpoint").data(endpoint_url);

    let stream =
        stream::once(async move { Ok(initial_event) }).chain(ReceiverStream::new(rx).map(Ok));

    Sse::new(stream)
}

pub async fn messages_handler(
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
            let response = process_jsonrpc(request, &project_root, &audit_log, &tool_call_count).await;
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
            let response = process_jsonrpc(request, &state.project_root, &state.audit_log, &state.tool_call_count).await;
            let response_json = serde_json::to_string(&response)?;
            println!("{}", response_json);
        }
    }
    Ok(())
}

pub async fn start() {
    let args: Vec<String> = std::env::args().collect();
    let state = AppState::default();

    if args.iter().any(|arg| arg == "--stdio") {
        let stdin = tokio::io::stdin();
        let reader = BufReader::new(stdin);
        let _ = run_stdio(reader, state).await;
    } else {
        let port = std::env::var("FURNACE_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(3000);
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        if let Ok(listener) = TcpListener::bind(addr).await {
            println!("The Furnace is burning on {}", addr);
            run_server(listener, state).await;
        }
    }
}

#[cfg(not(test))]
#[tokio::main]
async fn main() {
    start().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn test_mcp_initialize() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            run_server(listener, AppState::default()).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();

        let mut body = resp.bytes_stream();

        // 1. Get endpoint
        let first_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let first_event = first_event_res.unwrap();
        let event_text = String::from_utf8(first_event.to_vec()).unwrap();
        assert!(event_text.contains("event: endpoint"));

        // Extract endpoint from "data: /messages\n\n"
        let endpoint = event_text
            .lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();

        // 2. Send initialize request
        let init_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "test-client", "version": "1.0.0" }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&init_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        // 3. Get response from SSE stream
        let second_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let second_event = second_event_res.unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();

        assert!(event_text.contains("event: message"));
        let data = event_text
            .lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();

        let init_res: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(init_res["id"], 1);
        assert_eq!(init_res["result"]["serverInfo"]["name"], "the-furnace");
    }

    #[tokio::test]
    async fn test_mcp_list_tools() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            run_server(listener, AppState::default()).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();

        let mut body = resp.bytes_stream();

        // 1. Get endpoint
        let first_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let first_event = first_event_res.unwrap();
        let event_text = String::from_utf8(first_event.to_vec()).unwrap();

        let endpoint = event_text
            .lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();

        // 2. Send list tools request
        let list_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&list_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        // 3. Get response from SSE stream
        let second_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let second_event = second_event_res.unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();

        assert!(event_text.contains("event: message"));
        let data = event_text
            .lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();

        let list_res: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(list_res["id"], 2);

        let tools = list_res["result"]["tools"]
            .as_array()
            .expect("tools should be an array");
        assert!(tools.iter().any(|t| t["name"] == "read_manifest"));
        assert!(tools.iter().any(|t| t["name"] == "add_worktree"));
    }

    #[tokio::test]
    async fn test_mcp_invalid_session() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            run_server(listener, AppState::default()).await;
        });

        let client = reqwest::Client::new();
        let msg_url = format!("http://{}/messages?sessionId=invalid", addr);
        let init_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        });
        let msg_resp = client.post(msg_url).json(&init_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_mcp_tool_call_audit_trail() {
        let forge_dir = tempfile::tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(&forge_path)),
        };

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            run_server(listener, state).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();

        let first_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let first_event = first_event_res.unwrap();
        let event_text = String::from_utf8(first_event.to_vec()).unwrap();
        let endpoint = event_text
            .lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();

        // 2. Send tools/call request
        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "sanitize",
                "arguments": {}
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        // 3. Wait a bit for the async task to finish and record the audit
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        // 4. Verify audit log exists and contains the entry
        let audit_log_path = forge_path.join("audit").join("audit.log");
        assert!(audit_log_path.exists());

        let log_content = std::fs::read_to_string(audit_log_path).unwrap();
        assert!(log_content.contains("\"tool\":\"sanitize\""));
        assert!(log_content.contains("\"parameters\":{}"));
    }

    #[tokio::test]
    async fn test_main() {
        unsafe {
            std::env::set_var("FURNACE_PORT", "0");
        }
        let handle = tokio::spawn(async {
            start().await;
        });
        // Just let it start and then abort
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        handle.abort();
    }

    #[tokio::test]
    async fn test_health_check() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            run_server(listener, AppState::default()).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/health", addr);
        let resp = client.get(url).send().await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.text().await.unwrap(), "OK");
    }

    #[tokio::test]
    async fn test_stdio_mode() {
        let forge_dir = tempfile::tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let forge_path = project_root.join("forge");
        std::fs::create_dir(&forge_path).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(&forge_path)),
        };

        // Initialize request
        let init_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "initialize".to_string(),
            params: serde_json::json!({}),
        };

        let response = process_jsonrpc(init_req, &state.project_root, &state.audit_log, &state.tool_call_count).await;
        assert_eq!(response.id, 1);
        assert_eq!(response.result["serverInfo"]["name"], "the-furnace");

        // Unknown method
        let unknown_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "unknown".to_string(),
            params: serde_json::json!({}),
        };
        let response = process_jsonrpc(unknown_req, &state.project_root, &state.audit_log, &state.tool_call_count).await;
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
        let res = process_jsonrpc(req, &project_root, &audit_log, &std::sync::atomic::AtomicU32::new(0)).await;
        assert!(
            res.result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Method not found")
        );
    }

    #[tokio::test]
    async fn test_run_stdio_logic() {
        let forge_dir = tempfile::tempdir().unwrap();
        let project_root = forge_dir.path().to_path_buf();
        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(project_root.join("forge"))),
        };

        let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n";
        let reader = tokio::io::BufReader::new(input.as_bytes());

        let result = run_stdio(reader, state).await;
        assert!(result.is_ok());
    }
}
