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
use std::sync::{Arc, RwLock};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

mod tools;

#[derive(Clone, Default)]
pub struct AppState {
    pub sessions: Arc<RwLock<HashMap<String, mpsc::Sender<Event>>>>,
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

pub async fn run_server(listener: TcpListener) {
    let state = AppState::default();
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
            } else if request.method == "listTools" {
                let response = JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: tools::list_tools(),
                };
                let event = Event::default()
                    .event("message")
                    .data(serde_json::to_string(&response).unwrap());
                let _ = tx.send(event).await;
            } else if request.method == "callTool" {
                let name = request.params["name"].as_str().unwrap_or_default();
                let arguments = &request.params["arguments"];
                
                let result = tools::call_tool(name, arguments);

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
        run_server(listener).await;
    }
}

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
            run_server(listener).await;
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
            run_server(listener).await;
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

        let list_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "listTools",
            "params": {}
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&list_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for listTools response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        assert!(event_text.contains("event: message"));
        let data = event_text.lines()
            .find(|l| l.starts_with("data: "))
            .map(|l| &l[6..])
            .unwrap();
        
        let list_res: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(list_res["id"], 2);
        let tools = list_res["result"]["tools"].as_array().expect("tools should be an array");
        
        let tool_names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(tool_names.contains(&"read_manifest"));
        assert!(tool_names.contains(&"write_manifest"));
        assert!(tool_names.contains(&"read_blueprint"));
        assert!(tool_names.contains(&"write_blueprint"));
        assert!(tool_names.contains(&"read_task"));
        assert!(tool_names.contains(&"write_task"));
    }

    #[tokio::test]
    async fn test_mcp_call_read_manifest() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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

        // Create a temporary manifest file
        let manifest_path = std::env::temp_dir().join(format!("manifest-{}.json", Uuid::new_v4()));
        let manifest_json = serde_json::json!({
            "project": "Test Project",
            "version": "1.0.0",
            "status": "DEVELOPMENT",
            "specifications": []
        });
        std::fs::write(&manifest_path, serde_json::to_string(&manifest_json).unwrap()).unwrap();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "callTool",
            "params": {
                "name": "read_manifest",
                "arguments": {
                    "path": manifest_path.to_str().unwrap()
                }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for callTool response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(
            event_text.lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()
        ).unwrap();
        
        assert_eq!(call_res["id"], 3);
        let content = &call_res["result"]["content"][0]["text"];
        let result_manifest: serde_json::Value = serde_json::from_str(content.as_str().unwrap()).unwrap();
        assert_eq!(result_manifest["project"], "Test Project");
    }

    #[tokio::test]
    async fn test_mcp_call_write_manifest() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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

        // Create a temporary manifest file path
        let manifest_path = std::env::temp_dir().join(format!("manifest-write-{}.json", Uuid::new_v4()));
        let manifest_json = serde_json::json!({
            "project": "New Project",
            "version": "1.1.0",
            "status": "APPROVED",
            "specifications": []
        });

        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "callTool",
            "params": {
                "name": "write_manifest",
                "arguments": {
                    "path": manifest_path.to_str().unwrap(),
                    "manifest": manifest_json
                }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for callTool response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(
            event_text.lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()
        ).unwrap();
        
        assert_eq!(call_res["id"], 4);
        assert!(!call_res["result"].get("isError").and_then(|v| v.as_bool()).unwrap_or(false));
        
        // Verify file was written
        let written_content = std::fs::read_to_string(&manifest_path).unwrap();
        let written_json: serde_json::Value = serde_json::from_str(&written_content).unwrap();
        assert_eq!(written_json["project"], "New Project");
    }

    #[tokio::test]
    async fn test_mcp_call_read_blueprint() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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

        // Create a temporary blueprint file
        let blueprint_path = std::env::temp_dir().join(format!("blueprint-{}.json", Uuid::new_v4()));
        let blueprint_json = serde_json::json!({
            "id": "B0001",
            "title": "Test Blueprint",
            "specification": "S0001",
            "status": "APPROVED"
        });
        std::fs::write(&blueprint_path, serde_json::to_string(&blueprint_json).unwrap()).unwrap();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "callTool",
            "params": {
                "name": "read_blueprint",
                "arguments": {
                    "path": blueprint_path.to_str().unwrap()
                }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for callTool response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(
            event_text.lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()
        ).unwrap();
        
        assert_eq!(call_res["id"], 5);
        let content = &call_res["result"]["content"][0]["text"];
        let result_blueprint: serde_json::Value = serde_json::from_str(content.as_str().unwrap()).unwrap();
        assert_eq!(result_blueprint["id"], "B0001");
    }

    #[tokio::test]
    async fn test_mcp_call_write_blueprint() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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

        // Create a temporary blueprint file path
        let blueprint_path = std::env::temp_dir().join(format!("blueprint-write-{}.json", Uuid::new_v4()));
        let blueprint_json = serde_json::json!({
            "id": "B0002",
            "title": "New Blueprint",
            "specification": "S0002",
            "status": "APPROVED"
        });

        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "callTool",
            "params": {
                "name": "write_blueprint",
                "arguments": {
                    "path": blueprint_path.to_str().unwrap(),
                    "blueprint": blueprint_json
                }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for callTool response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(
            event_text.lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()
        ).unwrap();
        
        assert_eq!(call_res["id"], 6);
        assert!(!call_res["result"].get("isError").and_then(|v| v.as_bool()).unwrap_or(false));
        
        // Verify file was written
        let written_content = std::fs::read_to_string(&blueprint_path).unwrap();
        let written_json: serde_json::Value = serde_json::from_str(&written_content).unwrap();
        assert_eq!(written_json["id"], "B0002");
    }

    #[tokio::test]
    async fn test_mcp_call_read_task() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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

        // Create a temporary task file
        let task_path = std::env::temp_dir().join(format!("task-{}.json", Uuid::new_v4()));
        let task_json = serde_json::json!({
            "id": "B0001-T01",
            "blueprint": "B0001",
            "title": "Test Task",
            "status": "PENDING",
            "depends_on": [],
            "blocks": [],
            "ears_requirements": ["The system shall work."]
        });
        std::fs::write(&task_path, serde_json::to_string(&task_json).unwrap()).unwrap();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "callTool",
            "params": {
                "name": "read_task",
                "arguments": {
                    "path": task_path.to_str().unwrap()
                }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for callTool response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(
            event_text.lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()
        ).unwrap();
        
        assert_eq!(call_res["id"], 7);
        let content = &call_res["result"]["content"][0]["text"];
        let result_task: serde_json::Value = serde_json::from_str(content.as_str().unwrap()).unwrap();
        assert_eq!(result_task["id"], "B0001-T01");
    }

    #[tokio::test]
    async fn test_mcp_call_write_task() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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

        // Create a temporary task file path
        let task_path = std::env::temp_dir().join(format!("task-write-{}.json", Uuid::new_v4()));
        let task_json = serde_json::json!({
            "id": "B0001-T02",
            "blueprint": "B0001",
            "title": "Another Task",
            "status": "PENDING",
            "depends_on": ["B0001-T01"],
            "blocks": [],
            "ears_requirements": ["The system shall also work."]
        });

        let call_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "callTool",
            "params": {
                "name": "write_task",
                "arguments": {
                    "path": task_path.to_str().unwrap(),
                    "task": task_json
                }
            }
        });

        let msg_url = format!("http://{}{}", addr, endpoint);
        let msg_resp = client.post(msg_url).json(&call_req).send().await.unwrap();
        assert_eq!(msg_resp.status(), StatusCode::ACCEPTED);

        let second_event_res = tokio::time::timeout(
            tokio::time::Duration::from_secs(2),
            futures_util::StreamExt::next(&mut body)
        ).await.expect("Timeout waiting for callTool response");
        
        let second_event = second_event_res.unwrap().unwrap();
        let event_text = String::from_utf8(second_event.to_vec()).unwrap();
        
        let call_res: serde_json::Value = serde_json::from_str(
            event_text.lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()
        ).unwrap();
        
        assert_eq!(call_res["id"], 8);
        assert!(!call_res["result"].get("isError").and_then(|v| v.as_bool()).unwrap_or(false));
        
        // Verify file was written
        let written_content = std::fs::read_to_string(&task_path).unwrap();
        let written_json: serde_json::Value = serde_json::from_str(&written_content).unwrap();
        assert_eq!(written_json["id"], "B0001-T02");
    }

    #[tokio::test]
    async fn test_mcp_call_tool_not_found() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let first_event = futures_util::StreamExt::next(&mut resp.bytes_stream()).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 9, "method": "callTool",
            "params": { "name": "unknown_tool", "arguments": {} }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
    }

    #[tokio::test]
    async fn test_mcp_call_read_manifest_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event = futures_util::StreamExt::next(&mut body).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 10, "method": "callTool",
            "params": { "name": "read_manifest", "arguments": { "path": "/non/existent/path" } }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
        let second_event = tokio::time::timeout(tokio::time::Duration::from_secs(2), futures_util::StreamExt::next(&mut body)).await.unwrap().unwrap().unwrap();
        let data = String::from_utf8(second_event.to_vec()).unwrap().lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();
        let res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert!(res["result"]["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_mcp_call_write_manifest_invalid_format() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event = futures_util::StreamExt::next(&mut body).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 11, "method": "callTool",
            "params": { "name": "write_manifest", "arguments": { "path": "path", "manifest": { "invalid": true } } }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
        let second_event = tokio::time::timeout(tokio::time::Duration::from_secs(2), futures_util::StreamExt::next(&mut body)).await.unwrap().unwrap().unwrap();
        let data = String::from_utf8(second_event.to_vec()).unwrap().lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();
        let res: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert!(res["result"]["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_mcp_call_read_blueprint_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event = futures_util::StreamExt::next(&mut body).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 12, "method": "callTool",
            "params": { "name": "read_blueprint", "arguments": { "path": "/non/existent/path" } }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
        let second_event = tokio::time::timeout(tokio::time::Duration::from_secs(2), futures_util::StreamExt::next(&mut body)).await.unwrap().unwrap().unwrap();
        let res: serde_json::Value = serde_json::from_str(String::from_utf8(second_event.to_vec()).unwrap().lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()).unwrap();
        assert!(res["result"]["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_mcp_call_write_blueprint_invalid_format() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event = futures_util::StreamExt::next(&mut body).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 13, "method": "callTool",
            "params": { "name": "write_blueprint", "arguments": { "path": "path", "blueprint": { "invalid": true } } }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
        let second_event = tokio::time::timeout(tokio::time::Duration::from_secs(2), futures_util::StreamExt::next(&mut body)).await.unwrap().unwrap().unwrap();
        let res: serde_json::Value = serde_json::from_str(String::from_utf8(second_event.to_vec()).unwrap().lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()).unwrap();
        assert!(res["result"]["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_mcp_call_read_task_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event = futures_util::StreamExt::next(&mut body).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 14, "method": "callTool",
            "params": { "name": "read_task", "arguments": { "path": "/non/existent/path" } }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
        let second_event = tokio::time::timeout(tokio::time::Duration::from_secs(2), futures_util::StreamExt::next(&mut body)).await.unwrap().unwrap().unwrap();
        let res: serde_json::Value = serde_json::from_str(String::from_utf8(second_event.to_vec()).unwrap().lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()).unwrap();
        assert!(res["result"]["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_mcp_call_write_task_invalid_format() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { run_server(listener).await; });
        let client = reqwest::Client::new();
        let url = format!("http://{}/sse", addr);
        let resp = client.get(url).send().await.unwrap();
        let mut body = resp.bytes_stream();
        let first_event = futures_util::StreamExt::next(&mut body).await.unwrap().unwrap();
        let endpoint = String::from_utf8(first_event.to_vec()).unwrap().lines()
            .find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap().to_string();

        let call_req = serde_json::json!({
            "jsonrpc": "2.0", "id": 15, "method": "callTool",
            "params": { "name": "write_task", "arguments": { "path": "path", "task": { "invalid": true } } }
        });
        client.post(format!("http://{}{}", addr, endpoint)).json(&call_req).send().await.unwrap();
        let second_event = tokio::time::timeout(tokio::time::Duration::from_secs(2), futures_util::StreamExt::next(&mut body)).await.unwrap().unwrap().unwrap();
        let res: serde_json::Value = serde_json::from_str(String::from_utf8(second_event.to_vec()).unwrap().lines().find(|l| l.starts_with("data: ")).map(|l| &l[6..]).unwrap()).unwrap();
        assert!(res["result"]["isError"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn test_mcp_invalid_session() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        
        tokio::spawn(async move {
            run_server(listener).await;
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