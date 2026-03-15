use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
};
use futures_util::stream::{self, Stream};
use tokio::sync::mpsc;
use crate::state::{AppState, MessageQuery};
use crate::rpc::{process_jsonrpc, JsonRpcRequest};

pub async fn run_server(addr: String, state: AppState) -> anyhow::Result<()> {
    let app = Router::new()
        .route("/sse", get(sse_handler))
        .route("/messages", post(messages_handler))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("The Furnace active on {}", addr);
    axum::serve(listener, app).await?;
    Ok(())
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
