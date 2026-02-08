use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
    Json, Router,
};
use futures_util::stream::{self, Stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<RwLock<HashMap<String, mpsc::Sender<Event>>>>,
    pub project_root: PathBuf,
    pub audit_log: Arc<forge_core::audit::AuditLog>,
}

impl Default for AppState {
    fn default() -> Self {
        let project_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let forge_dir = project_root.join("forge");
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_dir)),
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
        .with_state(state);
    axum::serve(listener, app).await.unwrap();
}

pub async fn sse_handler(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let session_id = Uuid::new_v4().to_string();
    let (tx, rx) = mpsc::channel(100);

    state.sessions.write().unwrap().insert(session_id.clone(), tx.clone());

    let endpoint_url = format!("/messages?sessionId={}", session_id);
    let initial_event = Event::default().event("endpoint").data(endpoint_url);

    let stream = stream::once(async move { Ok(initial_event) })
        .chain(ReceiverStream::new(rx).map(Ok));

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
        tokio::spawn(async move {
            if request.method == "initialize" {
                let response = JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: serde_json::json!({
                        "protocolVersion": "2024-11-05",
                        "capabilities": {
                            "tools": {}
                        },
                        "serverInfo": {
                            "name": "the-furnace",
                            "version": "0.1.0"
                        }
                    }),
                };
                let event = Event::default()
                    .event("message")
                    .data(serde_json::to_string(&response).unwrap());
                let _ = tx.send(event).await;
            } else if request.method == "tools/list" {
                let response = JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: serde_json::json!({
                        "tools": [
                            {
                                "name": "add_worktree",
                                "description": "Add a new git worktree",
                                "inputSchema": {
                                    "type": "object",
                                    "properties": {
                                        "branch": { "type": "string" },
                                        "path": { "type": "string" }
                                    },
                                    "required": ["branch", "path"]
                                }
                            },
                            {
                                "name": "remove_worktree",
                                "description": "Remove a git worktree",
                                "inputSchema": {
                                    "type": "object",
                                    "properties": {
                                        "path": { "type": "string" }
                                    },
                                    "required": ["path"]
                                }
                            },
                            {
                                "name": "sanitize",
                                "description": "Clean untracked files from the workspace",
                                "inputSchema": {
                                    "type": "object",
                                    "properties": {},
                                    "required": []
                                }
                            }
                        ]
                    }),
                };
                let event = Event::default()
                    .event("message")
                    .data(serde_json::to_string(&response).unwrap());
                let _ = tx.send(event).await;
            } else if request.method == "tools/call" {
                let params = request.params.as_object().unwrap();
                let name = params.get("name").unwrap().as_str().unwrap();
                let arguments = params.get("arguments").unwrap_or(&serde_json::json!({})).clone();
                
                let start_time = std::time::Instant::now();
                let result = match name {
                    "add_worktree" => {
                        let branch = arguments.get("branch").and_then(|v| v.as_str()).unwrap_or("");
                        let path = arguments.get("path").and_then(|v| v.as_str()).unwrap_or("");
                        let manager = forge_core::workspace::WorkspaceManager::new(&project_root);
                        match manager.add_worktree(branch, path) {
                            Ok(_) => serde_json::json!({
                                "content": [{ "type": "text", "text": format!("Worktree added for branch {} at path {}", branch, path) }]
                            }),
                            Err(e) => serde_json::json!({
                                "isError": true,
                                "content": [{ "type": "text", "text": format!("Error: {}", e) }]
                            }),
                        }
                    }
                    "remove_worktree" => {
                        let path = arguments.get("path").and_then(|v| v.as_str()).unwrap_or("");
                        let manager = forge_core::workspace::WorkspaceManager::new(&project_root);
                        match manager.remove_worktree(path) {
                            Ok(_) => serde_json::json!({
                                "content": [{ "type": "text", "text": format!("Worktree at path {} removed", path) }]
                            }),
                            Err(e) => serde_json::json!({
                                "isError": true,
                                "content": [{ "type": "text", "text": format!("Error: {}", e) }]
                            }),
                        }
                    }
                    "sanitize" => {
                        let manager = forge_core::workspace::WorkspaceManager::new(&project_root);
                        match manager.sanitize() {
                            Ok(_) => serde_json::json!({
                                "content": [{ "type": "text", "text": "Workspace sanitized" }]
                            }),
                            Err(e) => serde_json::json!({
                                "isError": true,
                                "content": [{ "type": "text", "text": format!("Error: {}", e) }]
                            }),
                        }
                    }
                    _ => serde_json::json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": format!("Unknown tool: {}", name) }]
                    }),
                };

                let duration = start_time.elapsed().as_millis() as u64;
                let _ = state.audit_log.record(name, arguments, result.clone(), duration);

                let response = JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result,
                };
                let event = Event::default()
                    .event("message")
                    .data(serde_json::to_string(&response).unwrap());
                let _ = tx.send(event).await;
            }
        });
        StatusCode::ACCEPTED
    } else {
        StatusCode::NOT_FOUND
    }
}

pub async fn start() {
    let port = std::env::var("FURNACE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    if let Ok(listener) = TcpListener::bind(addr).await {
        println!("The Furnace is burning on {}", addr);
        run_server(listener, AppState::default()).await;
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
        let endpoint = event_text.lines()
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
        let data = event_text.lines()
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
        
        let endpoint = event_text.lines()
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
        let data = event_text.lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();
        
        let list_res: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(list_res["id"], 2);
        
        let tools = list_res["result"]["tools"].as_array().expect("tools should be an array");
        assert!(tools.iter().any(|t| t["name"] == "add_worktree"));
        assert!(tools.iter().any(|t| t["name"] == "remove_worktree"));
        assert!(tools.iter().any(|t| t["name"] == "sanitize"));
    }

    #[tokio::test]
    async fn test_mcp_call_sanitize() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener, AppState::default()).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        
        let mut body = resp.bytes_stream();
        
        let first_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let first_event = first_event_res.unwrap();
        let event_text = String::from_utf8(first_event.to_vec()).unwrap();
        
        let endpoint = event_text.lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();

        // Send call tool request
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

        let second_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let second_event = second_event_res.unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        assert!(event_text.contains("event: message"));
        let data = event_text.lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(call_res["id"], 3);
        assert!(call_res["result"]["content"][0]["text"].as_str().unwrap().contains("sanitized"));
    }

    #[tokio::test]
    async fn test_mcp_call_worktree_ops() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        let temp_dir = tempfile::tempdir().unwrap();
        let project_root = temp_dir.path().to_path_buf();
        
        // Initialize git repo
        std::process::Command::new("git")
            .arg("init")
            .arg(&project_root)
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(&["config", "user.email", "you@example.com"])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(&["config", "user.name", "Your Name"])
            .output()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&project_root)
            .args(&["commit", "--allow-empty", "-m", "initial commit"])
            .output()
            .unwrap();

        let forge_dir = project_root.join("forge");
        std::fs::create_dir_all(&forge_dir).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root: project_root.clone(),
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_dir)),
        };

        tokio::spawn(async move {
            run_server(listener, state).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let first_event = first_event_res.unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let msg_url = format!("http://{}{}", addr, endpoint);

        // 1. Add worktree
        let wt_path = project_root.parent().unwrap().join("wt_test");
        let add_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "add_worktree",
                "arguments": {
                    "branch": "test-wt-branch",
                    "path": wt_path.to_str().unwrap()
                }
            }
        });
        client.post(&msg_url).json(&add_req).send().await.unwrap();
        
        let next_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let data = String::from_utf8(next_event_res.unwrap().to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let add_res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert_eq!(add_res["id"], 4);
        assert!(add_res["result"]["content"][0]["text"].as_str().unwrap().contains("Worktree added"));
        assert!(wt_path.exists());

        // 2. Remove worktree
        let remove_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "remove_worktree",
                "arguments": {
                    "path": wt_path.to_str().unwrap()
                }
            }
        });
        client.post(&msg_url).json(&remove_req).send().await.unwrap();
        
        let next_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let data = String::from_utf8(next_event_res.unwrap().to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let remove_res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert_eq!(remove_res["id"], 5);
        assert!(remove_res["result"]["content"][0]["text"].as_str().unwrap().contains("removed"));
        assert!(!wt_path.exists());
        
        // 3. Verify audit log
        let audit_log_path = project_root.join("forge").join("audit.log");
        assert!(audit_log_path.exists());
        let log_content = std::fs::read_to_string(audit_log_path).unwrap();
        assert!(log_content.contains("add_worktree"));
        assert!(log_content.contains("remove_worktree"));
    }

    #[tokio::test]
    async fn test_mcp_call_tool_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        // Non-git directory to trigger errors
        let temp_dir = tempfile::tempdir().unwrap();
        let project_root = temp_dir.path().to_path_buf();
        let forge_dir = project_root.join("forge");
        std::fs::create_dir_all(&forge_dir).unwrap();

        let state = AppState {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            project_root,
            audit_log: Arc::new(forge_core::audit::AuditLog::new(forge_dir)),
        };

        tokio::spawn(async move {
            run_server(listener, state).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let first_event = first_event_res.unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let msg_url = format!("http://{}{}", addr, endpoint);

        // 1. Unknown tool
        let unknown_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": { "name": "unknown_tool", "arguments": {} }
        });
        client.post(&msg_url).json(&unknown_req).send().await.unwrap();
        let next_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let data = String::from_utf8(next_event_res.unwrap().to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let unknown_res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert!(unknown_res["result"]["isError"].as_bool().unwrap());
        assert!(unknown_res["result"]["content"][0]["text"].as_str().unwrap().contains("Unknown tool"));

        // 2. Sanitize error (not a git repo)
        let sanitize_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": { "name": "sanitize", "arguments": {} }
        });
        client.post(&msg_url).json(&sanitize_req).send().await.unwrap();
        let next_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let data = String::from_utf8(next_event_res.unwrap().to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let sanitize_res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert!(sanitize_res["result"]["isError"].as_bool().unwrap());
        assert!(sanitize_res["result"]["content"][0]["text"].as_str().unwrap().contains("Error"));

        // 3. add_worktree error (not a git repo)
        let add_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "add_worktree",
                "arguments": { "branch": "b", "path": "p" }
            }
        });
        client.post(&msg_url).json(&add_req).send().await.unwrap();
        let next_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let data = String::from_utf8(next_event_res.unwrap().to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let add_res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert!(add_res["result"]["isError"].as_bool().unwrap());

        // 4. remove_worktree error (not a git repo)
        let remove_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": {
                "name": "remove_worktree",
                "arguments": { "path": "p" }
            }
        });
        client.post(&msg_url).json(&remove_req).send().await.unwrap();
        let next_event_res = futures_util::StreamExt::next(&mut body).await.unwrap();
        let data = String::from_utf8(next_event_res.unwrap().to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap().to_string();
        let remove_res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert!(remove_res["result"]["isError"].as_bool().unwrap());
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
    async fn test_main() {
        unsafe { std::env::set_var("FURNACE_PORT", "0"); }
        let handle = tokio::spawn(async {
            start().await;
        });
        // Just let it start and then abort
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        handle.abort();
    }
}