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
                        "capabilities": {},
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