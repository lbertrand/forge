use tokio::io::AsyncBufReadExt;
use crate::state::AppState;
use crate::rpc::{process_jsonrpc, JsonRpcRequest};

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

pub async fn run_stdio_with_logging<R>(reader: R, state: AppState) 
where 
    R: tokio::io::AsyncBufRead + Unpin + Send + 'static 
{
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let project_root = state.project_root.clone();
    let audit_log = state.audit_log.clone();
    let tool_call_count = state.tool_call_count.clone();

    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            eprintln!("{}", msg);
        }
    });

    let mut lines = reader.lines();
    while let Ok(Some(l)) = lines.next_line().await {
        if let Ok(request) = serde_json::from_str::<JsonRpcRequest>(&l) {
            let response =
                process_jsonrpc(request, &project_root, &audit_log, &tool_call_count).await;
            let response_json = serde_json::to_string(&response).unwrap();
            println!("{}", response_json);
        }
    }
}
