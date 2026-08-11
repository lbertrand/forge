use crate::rpc::{JsonRpcRequest, JsonRpcResponse, process_jsonrpc};
use crate::state::{AppState, MessageQuery};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
};
use forge_core::pure::task_machine::role::AgentRole;
use futures_util::stream::{self, Stream};
use std::sync::Arc;
use tokio::sync::mpsc;

pub async fn run_server(addr: String, state: AppState) -> anyhow::Result<()> {
    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/metadata", get(metadata_handler))
        .route("/sse", get(sse_handler))
        .route("/messages", post(messages_handler))
        .route("/initialize", post(initialize_handler))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    eprintln!("The Furnace active on {}", addr);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health_handler() -> StatusCode {
    StatusCode::OK
}

async fn metadata_handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "result": {
            "serverInfo": {
                "name": "furnace",
                "version": env!("CARGO_PKG_VERSION")
            }
        }
    }))
}

async fn initialize_handler(
    State(state): State<AppState>,
    Json(request): Json<JsonRpcRequest>,
) -> Json<JsonRpcResponse> {
    let project_root = state.project_root.clone();
    let tool_call_count = state.tool_call_count.clone();
    let response = process_jsonrpc(request, &project_root, &tool_call_count, None).await;
    Json(response)
}

async fn sse_handler(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Query(query): Query<MessageQuery>,
) -> Sse<impl Stream<Item = Result<Event, mpsc::error::SendError<Event>>>> {
    let (tx, rx) = mpsc::channel(100);

    let mut query_params = std::collections::HashMap::new();
    query_params.insert("session_id".to_string(), query.session_id.clone());
    if let Some(ref r) = query.role {
        query_params.insert("role".to_string(), r.clone());
    }
    if let Some(ref ar) = query.agent_role {
        query_params.insert("agent_role".to_string(), ar.clone());
    }
    if let Some(ref s) = query.scope {
        query_params.insert("scope".to_string(), s.clone());
    }
    if let Some(ref g) = query.global_id {
        query_params.insert("global_id".to_string(), g.clone());
    }

    // Resolve initial role and scope for the session
    let (role, scope) = crate::rpc::resolve_role_and_scope(
        &crate::rpc::JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::Value::Number(0.into()),
            method: "dummy".to_string(),
            params: serde_json::Value::Object(serde_json::Map::new()),
        },
        Some(&headers),
        Some(&query_params),
        state.role,
        state.scope.clone(),
    );

    let mut sessions = state.sessions.write().await;
    let metadata = if let Some((_, existing_metadata)) = sessions.get(&query.session_id) {
        let mut meta = existing_metadata.clone();
        // Update if new info provided
        if let Some(r) = role {
            meta.role = r;
        }
        if let Some(s) = scope {
            meta.scope = Some(s);
        }
        meta
    } else {
        crate::state::SessionMetadata {
            role: role.unwrap_or(AgentRole::Foreman), // Default to Foreman if unresolved
            scope,
            transition_call_count: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        }
    };

    sessions.insert(query.session_id.clone(), (tx, metadata));
    drop(sessions);

    Sse::new(stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|event| (Ok(event), rx))
    }))
}

async fn messages_handler(
    State(state): State<AppState>,
    _headers: axum::http::HeaderMap,
    Query(query): Query<MessageQuery>,
    Json(request): Json<JsonRpcRequest>,
) -> StatusCode {
    let sessions = state.sessions.read().await;
    if let Some((tx, metadata)) = sessions.get(&query.session_id) {
        let tx = tx.clone();
        let metadata = metadata.clone();
        let project_root = state.project_root.clone();
        let tool_call_count = state.tool_call_count.clone();

        tokio::spawn(async move {
            let response =
                process_jsonrpc(request, &project_root, &tool_call_count, Some(metadata)).await;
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

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http::{Request, StatusCode};
    use tempfile::tempdir;
    use tower::ServiceExt;

    mod when_handling_http_requests {
        use super::*;

        #[tokio::test]
        async fn should_return_ok_status_on_health_check() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let app = Router::new()
                .route("/health", get(health_handler))
                .with_state(state);

            let req = Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap();
            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }

        #[tokio::test]
        async fn should_return_version_info_on_metadata() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let app = Router::new()
                .route("/metadata", get(metadata_handler))
                .with_state(state);

            let req = Request::builder()
                .uri("/metadata")
                .body(Body::empty())
                .unwrap();
            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }

        #[tokio::test]
        async fn should_successfully_initialize_session() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let app = Router::new()
                .route("/initialize", post(initialize_handler))
                .with_state(state);

            let rpc_req = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {}
            });

            let req = Request::builder()
                .method("POST")
                .uri("/initialize")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_string(&rpc_req).unwrap()))
                .unwrap();
            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }

        #[tokio::test]
        async fn should_establish_sse_stream_and_accept_subsequent_messages() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let app = Router::new()
                .route("/sse", get(sse_handler))
                .route("/messages", post(messages_handler))
                .with_state(state);

            // 1. Trigger SSE handler to register session
            let req = Request::builder()
                .uri("/sse?session_id=test-session")
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);

            // 2. Post message to that session
            let rpc_req = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/list",
                "params": {}
            });
            let req = Request::builder()
                .method("POST")
                .uri("/messages?session_id=test-session")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_string(&rpc_req).unwrap()))
                .unwrap();
            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::ACCEPTED);
        }

        #[tokio::test]
        async fn should_properly_handover_sse_sessions_and_receive_events() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let (tx, mut rx) = tokio::sync::mpsc::channel(10);

            let metadata = crate::state::SessionMetadata {
                role: AgentRole::Foreman,
                scope: None,
                transition_call_count: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            };

            // Manual insertion into state to simulate SSE handler
            state
                .sessions
                .write()
                .await
                .insert("test-sid".to_string(), (tx, metadata));

            let app = Router::new()
                .route("/messages", post(messages_handler))
                .with_state(state);

            let rpc_req = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/list",
                "params": {}
            });

            let req = Request::builder()
                .method("POST")
                .uri("/messages?session_id=test-sid")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_string(&rpc_req).unwrap()))
                .unwrap();

            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::ACCEPTED);

            // Verify event was sent
            let _event = rx.recv().await.unwrap();
        }

        #[tokio::test]
        async fn should_reject_messages_for_non_existent_sessions() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let app = Router::new()
                .route("/messages", post(messages_handler))
                .with_state(state);

            let rpc_req = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/list",
                "params": {}
            });

            let req = Request::builder()
                .method("POST")
                .uri("/messages?session_id=unknown")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_string(&rpc_req).unwrap()))
                .unwrap();

            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::NOT_FOUND);
        }

        #[tokio::test]
        async fn should_reject_messages_without_session_id() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let app = Router::new()
                .route("/messages", post(messages_handler))
                .with_state(state);

            let req = Request::builder()
                .method("POST")
                .uri("/messages")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();

            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        }
    }

    mod when_running_tcp_server {
        use super::*;

        #[tokio::test]
        async fn should_successfully_listen_and_start_server() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let addr = "127.0.0.1:0".to_string();

            let handle = tokio::spawn(async move { run_server(addr, state).await });

            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            assert!(!handle.is_finished());
            handle.abort();
        }

        #[tokio::test]
        async fn should_fail_to_bind_on_invalid_address() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let res = run_server("invalid:addr".to_string(), state).await;
            assert!(res.is_err());
        }
    }
}
