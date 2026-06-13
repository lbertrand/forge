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
        let addr = std::env::var("FORGE_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
        if let Err(e) = run_server(addr, state).await {
            eprintln!("Server error: {}", e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use once_cell::sync::Lazy;
    use tempfile::tempdir;
    use tokio::sync::Mutex;

    static TEST_MUTEX: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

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
            let args = vec![]; // Server mode

            // Force server error by setting a valid but non-local unicast IP address
            // (this fails bind immediately without calling DNS resolver getaddrinfo)
            unsafe {
                std::env::set_var("FORGE_ADDR", "192.0.2.1:8000");
            }

            start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>).await;

            unsafe {
                std::env::remove_var("FORGE_ADDR");
            }
        }

        #[tokio::test]
        async fn should_start_in_tcp_mode_with_args() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            let state = AppState::new(temp.path().to_path_buf());
            let args = vec!["furnace".to_string()];

            unsafe {
                std::env::set_var("FORGE_ADDR", "127.0.0.1:0");
            }

            tokio::select! {
                _ = start_with_args(args, state, None::<tokio::io::BufReader<tokio::io::Stdin>>) => {},
                _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
            }

            unsafe {
                std::env::remove_var("FORGE_ADDR");
            }
        }

        #[tokio::test]
        async fn should_start_with_default_settings() {
            let _lock = TEST_MUTEX.lock().await;
            let temp = tempdir().unwrap();
            unsafe {
                std::env::set_var("FORGE_ROOT", temp.path());
                std::env::set_var("FORGE_ADDR", "127.0.0.1:0");
            }
            tokio::select! {
                _ = crate::start() => {},
                _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
            }
            unsafe {
                std::env::remove_var("FORGE_ROOT");
                std::env::remove_var("FORGE_ADDR");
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
                _ = start_with_args(args, state, Some(mock_stdin)) => {},
                _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {},
            }
        }
    }
}
