use anyhow::Result;
use std::fs;
use std::path::PathBuf;

struct LockFileGuard {
    path: PathBuf,
}

impl LockFileGuard {
    fn create(path: PathBuf) -> Result<Self> {
        use std::io::Write;
        let pid = std::process::id().to_string();
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    anyhow::anyhow!(
                        "The Furnace lock file was created by another process concurrently."
                    )
                } else {
                    anyhow::Error::from(e)
                }
            })?;
        file.write_all(pid.as_bytes())?;
        Ok(Self { path })
    }
}

impl Drop for LockFileGuard {
    fn drop(&mut self) {
        if self.path.exists() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub async fn run(cwd: PathBuf) -> Result<()> {
    run_with_addr(cwd, None).await
}

pub async fn run_with_addr(cwd: PathBuf, addr: Option<String>) -> Result<()> {
    run_with_termination_and_addr(cwd, tokio::signal::ctrl_c(), addr).await
}

pub async fn run_with_termination<F>(cwd: PathBuf, termination: F) -> Result<()>
where
    F: std::future::Future<Output = std::io::Result<()>>,
{
    run_with_termination_and_addr(cwd, termination, None).await
}

pub async fn run_with_termination_and_addr<F>(
    cwd: PathBuf,
    termination: F,
    addr: Option<String>,
) -> Result<()>
where
    F: std::future::Future<Output = std::io::Result<()>>,
{
    println!("Starting The Furnace...");
    let forge_dir = cwd.join("forge");
    let runtime_dir = forge_dir.join("_runtime");
    if !runtime_dir.exists() {
        fs::create_dir_all(&runtime_dir)?;
    }
    let lock_file_path = runtime_dir.join("furnace.lock");

    // Check if already running with stale lock detection
    if lock_file_path.exists()
        && let Ok(pid_str) = fs::read_to_string(&lock_file_path)
        && let Ok(pid) = pid_str.trim().parse::<i32>()
    {
        // Check if process actually exists (0 is a no-op signal that checks existence)
        let process_exists = {
            use std::process::{Command, Stdio};
            Command::new("kill")
                .arg("-0")
                .arg(pid.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };

        if process_exists {
            return Err(anyhow::anyhow!(
                "The Furnace is already running (PID: {}).",
                pid
            ));
        } else {
            println!(
                "Detected stale lock file from dead process {}. Overwriting...",
                pid
            );
            let _ = fs::remove_file(&lock_file_path);
        }
    }

    let _guard = LockFileGuard::create(lock_file_path)?;

    let addr = addr
        .or_else(|| std::env::var("FORGE_ADDR").ok())
        .unwrap_or_else(|| "0.0.0.0:3000".to_string());
    let state = furnace_mcp::AppState::new(cwd.clone());

    println!("Starting The Furnace on {}...", addr);
    println!("The Furnace is burning. Press Ctrl+C to stop.");

    // Wait for termination signal or server exit
    tokio::select! {
        res = furnace_mcp::run_server(addr, state) => {
            if let Err(e) = res {
                eprintln!("Server error: {}", e);
            }
        }
        _ = termination => {
            println!("\nReceived termination signal.");
        }
    }

    println!("The Furnace has cooled down.");
    Ok(())
}

pub fn stop(cwd: PathBuf, quiet: bool) -> Result<()> {
    let lock_file = cwd.join("forge/_runtime/furnace.lock");
    if !lock_file.exists() {
        if quiet {
            return Ok(());
        }
        return Err(anyhow::anyhow!(
            "The Furnace is not running (no lock file found)."
        ));
    }

    if let Ok(pid_str) = fs::read_to_string(&lock_file)
        && let Ok(pid) = pid_str.trim().parse::<i32>()
    {
        if !quiet {
            println!("Stopping The Furnace (PID: {})...", pid);
        }

        {
            use std::process::{Command, Stdio};
            // Try to kill the process quietly
            let _ = Command::new("kill")
                .arg("-15") // SIGTERM
                .arg(pid.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    let _ = fs::remove_file(lock_file);
    if !quiet {
        println!("The Furnace has been stopped.");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::sandbox::Sandbox;

    mod when_running_the_furnace {
        use super::*;

        #[tokio::test]
        async fn should_start_run_and_clean_up_lock_file() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();
            let lock_file = path.join("forge/_runtime/furnace.lock");

            // Use a future that completes immediately to test the full flow
            let result = run_with_termination(path, async { Ok(()) }).await;

            assert!(result.is_ok());
            // The lock file should be gone because of the guard
            assert!(!lock_file.exists());
        }

        #[tokio::test]
        async fn should_fail_to_run_if_furnace_is_already_running() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();

            // Spawn a dummy process that will stay alive for a bit
            let mut child = std::process::Command::new("sleep")
                .arg("10")
                .spawn()
                .expect("Failed to spawn dummy process");

            let pid = child.id();
            sandbox
                .write_file("forge/_runtime/furnace.lock", pid.to_string())
                .unwrap();

            // Use a future that completes immediately to avoid hanging
            let result = run_with_termination(path, async { Ok(()) }).await;

            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("is already running")
            );

            // Cleanup dummy process
            child.kill().ok();
            child.wait().ok();
        }

        #[tokio::test]
        async fn should_overwrite_stale_lock_file_of_dead_process() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();
            sandbox.create_dir("forge/_runtime").unwrap();
            // Use a PID that definitely doesn't exist
            sandbox
                .write_file("forge/_runtime/furnace.lock", "999999")
                .unwrap();

            let res = run_with_termination(path.to_path_buf(), async { Ok(()) }).await;
            assert!(res.is_ok());
        }
    }

    mod when_stopping_the_furnace {
        use super::*;

        #[test]
        fn should_fail_to_stop_if_furnace_is_not_running() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();
            let result = stop(path, false);
            assert!(result.is_err());
            assert_eq!(
                result.unwrap_err().to_string(),
                "The Furnace is not running (no lock file found)."
            );
        }

        #[test]
        fn should_succeed_to_stop_if_furnace_is_running() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();

            // Spawn a dummy process that will stay alive for a bit
            let mut child = {
                std::process::Command::new("sleep")
                    .arg("10")
                    .spawn()
                    .expect("Failed to spawn dummy process")
            };

            let pid = child.id();
            sandbox
                .write_file("forge/_runtime/furnace.lock", pid.to_string())
                .unwrap();

            let result = stop(path.clone(), false);
            assert!(result.is_ok());
            assert!(!sandbox.exists("forge/_runtime/furnace.lock"));

            // Clean up the dummy process if it's still there
            child.kill().ok();
            child.wait().ok();
        }

        #[test]
        fn should_clean_up_lock_file_even_if_running_process_not_found() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();

            // Use a PID that definitely doesn't exist (e.g., 999999)
            sandbox
                .write_file("forge/_runtime/furnace.lock", "999999")
                .unwrap();

            let result = stop(path.clone(), false);
            assert!(result.is_ok());
            assert!(!sandbox.exists("forge/_runtime/furnace.lock"));
        }

        #[test]
        fn should_clean_up_lock_file_even_if_pid_file_is_invalid() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();
            sandbox.create_dir("forge/_runtime").unwrap();
            sandbox
                .write_file("forge/_runtime/furnace.lock", "not-a-pid")
                .unwrap();
            let result = stop(path, false);
            assert!(result.is_ok());
            assert!(!sandbox.exists("forge/_runtime/furnace.lock"));
        }
    }

    mod when_using_lock_file_guard {
        use super::*;

        #[test]
        fn should_automatically_remove_lock_file_when_dropped() {
            let sandbox = Sandbox::new();
            let path = sandbox.path().join("test.lock");
            {
                let _guard = LockFileGuard::create(path.clone()).unwrap();
                assert!(path.exists());
            }
            assert!(!path.exists());
        }
    }
}
