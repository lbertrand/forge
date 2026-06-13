use crate::rpc::{JsonRpcRequest, process_jsonrpc};
use crate::state::AppState;
use tokio::io::AsyncBufReadExt;

pub async fn run_stdio_with_logging<R>(reader: R, state: AppState)
where
    R: tokio::io::AsyncBufRead + Unpin + Send + 'static,
{
    let (_tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let project_root = state.project_root.clone();
    let tool_call_count = state.tool_call_count.clone();

    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            eprintln!("{}", msg);
        }
    });

    let mut lines = reader.lines();
    let mut session_metadata: Option<crate::state::SessionMetadata> = None;

    while let Ok(Some(l)) = lines.next_line().await {
        if let Ok(request) = serde_json::from_str::<JsonRpcRequest>(&l) {
            if session_metadata.is_none() {
                let (role, scope) = crate::rpc::resolve_role_and_scope(
                    &request,
                    None,
                    None,
                    state.role,
                    state.scope.clone(),
                );
                session_metadata = Some(crate::state::SessionMetadata {
                    role: role.unwrap_or(forge_core::pure::task_machine::role::AgentRole::Foreman),
                    scope,
                    transition_call_count: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(
                        0,
                    )),
                });
            }

            let response = process_jsonrpc(
                request,
                &project_root,
                &tool_call_count,
                session_metadata.clone(),
            )
            .await;
            let response_json = serde_json::to_string(&response).unwrap();
            println!("{}", response_json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::tempdir;
    use tokio::io::BufReader;

    mod when_running_stdio_server {
        use super::*;

        #[tokio::test]
        async fn should_successfully_process_valid_jsonrpc_requests() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let input = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;
            let reader = BufReader::new(Cursor::new(input.as_bytes()));

            run_stdio_with_logging(reader, state).await;
        }

        #[tokio::test]
        async fn should_gracefully_ignore_invalid_json_inputs() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let input = "invalid\n";
            let reader = BufReader::new(Cursor::new(input.as_bytes()));

            run_stdio_with_logging(reader, state).await;
        }

        #[tokio::test]
        async fn should_gracefully_handle_tools_calls_with_invalid_parameters() {
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let input = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":"not a map"}"#;
            let input = format!("{}\n", input);
            let reader = tokio::io::BufReader::new(std::io::Cursor::new(input.into_bytes()));

            // We can use the real run_stdio_with_logging with mock reader
            run_stdio_with_logging(reader, state).await;
        }
    }
}
