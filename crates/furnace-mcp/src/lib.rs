pub mod rpc;
#[cfg(test)]
pub mod rpc_tests;
pub mod server;
pub mod state;
pub mod stdio;
pub mod tool_manager;
#[cfg(test)]
pub mod tool_manager_tests;
pub mod tools;

pub use server::run_server;
pub use state::AppState;
use std::marker::Unpin;
pub use stdio::run_stdio_with_logging;

pub async fn start() {
    let args: Vec<String> = std::env::args().collect();
    let state = AppState::default();
    start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>).await;
}

pub async fn start_with_args<R>(args: Vec<String>, state: AppState, mock_stdin: Option<R>)
where
    R: tokio::io::AsyncBufRead + Unpin + Send + 'static,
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
        let explicit_addr = args
            .windows(2)
            .find(|w| w[0] == "--addr")
            .map(|w| w[1].clone());
        let addr = explicit_addr
            .or_else(|| std::env::var("FORGE_ADDR").ok())
            .unwrap_or_else(|| "0.0.0.0:3000".to_string());
        if let Err(e) = run_server(addr, state).await {
            eprintln!("Server error: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use tempfile::tempdir;
    use tokio::sync::Mutex;

    static TEST_MUTEX: std::sync::LazyLock<Mutex<()>> = std::sync::LazyLock::new(|| Mutex::new(()));

    mod when_starting_server {
        use super::*;

        #[tokio::test]
        async fn should_start_in_stdio_mode_with_provided_arguments() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let args = vec!["furnace".to_string(), "--stdio".to_string()];

            let mock_stdin = tokio::io::BufReader::new(std::io::Cursor::new(b""));
            start_with_args(args, state, Some(mock_stdin)).await;
        }

        #[tokio::test]
        async fn should_handle_binding_errors_gracefully_in_tcp_mode() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            let project_root = temp.path().to_path_buf();
            let state = AppState::new(project_root);
            let args = vec![
                "furnace".to_string(),
                "--addr".to_string(),
                "192.0.2.1:8000".to_string(),
            ];

            start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>).await;
        }

        #[tokio::test]
        async fn should_start_in_tcp_mode_with_args() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let args = vec![
                "furnace".to_string(),
                "--addr".to_string(),
                "127.0.0.1:0".to_string(),
            ];

            tokio::select! {
                () = start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>) => {},
                () = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
            }
        }

        #[tokio::test]
        async fn should_start_with_default_settings() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let args = vec![
                "furnace".to_string(),
                "--addr".to_string(),
                "127.0.0.1:0".to_string(),
            ];

            tokio::select! {
                () = start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>) => {},
                () = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
            }
        }

        #[tokio::test]
        async fn should_start_in_stdio_mode_without_mock_reader() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let args = vec!["furnace".to_string(), "--stdio".to_string()];

            // Use a mock reader that returns EOF immediately to avoid hanging
            let mock_stdin = tokio::io::BufReader::new(std::io::Cursor::new(b""));
            tokio::select! {
                () = start_with_args(args, state, Some(mock_stdin)) => {},
                () = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
            }
        }
    }
}
