use anyhow::Result;
use std::fs;
use std::path::PathBuf;

struct LockFileGuard {
    path: PathBuf,
}

impl LockFileGuard {
    fn create(path: PathBuf) -> Result<Self> {
        fs::write(&path, std::process::id().to_string())?;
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
    run_with_termination(cwd, tokio::signal::ctrl_c()).await
}

pub async fn run_with_termination<F>(cwd: PathBuf, termination: F) -> Result<()>
where
    F: std::future::Future<Output = std::io::Result<()>>,
{
    println!("Starting The Furnace...");
    let forge_dir = cwd.join("forge");
    if !forge_dir.exists() {
        fs::create_dir_all(&forge_dir)?;
    }
    let lock_file_path = forge_dir.join("furnace.lock");

    // Check if already running
    if lock_file_path.exists() {
        let pid_str = fs::read_to_string(&lock_file_path)?;
        return Err(anyhow::anyhow!(
            "The Furnace is already running (PID: {}).",
            pid_str.trim()
        ));
    }

    let _guard = LockFileGuard::create(lock_file_path)?;

    println!("The Furnace is burning. Press Ctrl+C to stop.");

    // Wait for termination signal
    tokio::select! {
        _ = termination => {
            println!("\nReceived termination signal.");
        }
    }

    println!("The Furnace has cooled down.");
    Ok(())
}

pub fn stop(cwd: PathBuf) -> Result<()> {
    let lock_file = cwd.join("forge/furnace.lock");
    if !lock_file.exists() {
        return Err(anyhow::anyhow!(
            "The Furnace is not running (no lock file found)."
        ));
    }

    let pid_str = fs::read_to_string(&lock_file)?;
    let pid = pid_str.trim().parse::<i32>()?;

    println!("Stopping The Furnace (PID: {})...", pid);

    #[cfg(unix)]
    {
        use std::process::Command;
        // Try to kill the process
        let status = Command::new("kill")
            .arg("-15") // SIGTERM
            .arg(pid.to_string())
            .status()?;

        if status.success() {
            println!("Sent termination signal to process {}.", pid);
        } else {
            // If process doesn't exist, we should still clean up the lock file
            println!("Process {} not found or could not be terminated.", pid);
        }
    }

    #[cfg(windows)]
    {
        use std::process::Command;
        let _ = Command::new("taskkill")
            .arg("/F")
            .arg("/PID")
            .arg(pid.to_string())
            .status();
    }

    fs::remove_file(lock_file)?;
    println!("The Furnace has been stopped.");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::sandbox::Sandbox;

    #[tokio::test]
    async fn test_furnace_run_and_cleanup() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();
        let lock_file = path.join("forge/furnace.lock");

        // Use a future that completes immediately to test the full flow
        let result = run_with_termination(path, async { Ok(()) }).await;

        assert!(result.is_ok());
        // The lock file should be gone because of the guard
        assert!(!lock_file.exists());
    }

    #[test]
    fn test_lock_file_guard_drop() {
        let sandbox = Sandbox::new();
        let path = sandbox.path().join("test.lock");
        {
            let _guard = LockFileGuard::create(path.clone()).unwrap();
            assert!(path.exists());
        }
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn test_furnace_already_running() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();
        sandbox.write_file("forge/furnace.lock", "1234").unwrap();

        let result = run(path).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("already running"));
    }

    #[test]
    fn test_furnace_stop_fails_if_not_running() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();
        let result = stop(path);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "The Furnace is not running (no lock file found)."
        );
    }

    #[test]
    fn test_furnace_stop_succeeds_if_running() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();

        // Spawn a dummy process that will stay alive for a bit
        #[cfg(unix)]
        let mut child = {
            std::process::Command::new("sleep")
                .arg("10")
                .spawn()
                .expect("Failed to spawn dummy process")
        };
        #[cfg(windows)]
        let mut child = {
            std::process::Command::new("timeout")
                .arg("10")
                .spawn()
                .expect("Failed to spawn dummy process")
        };

        let pid = child.id();
        sandbox
            .write_file("forge/furnace.lock", pid.to_string())
            .unwrap();

        let result = stop(path.clone());
        assert!(result.is_ok());
        assert!(!sandbox.exists("forge/furnace.lock"));

        // Clean up the dummy process if it's still there
        let _ = child.kill();
    }

    #[test]
    fn test_furnace_stop_process_not_found() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();

        // Use a PID that definitely doesn't exist (e.g., 999999)
        sandbox.write_file("forge/furnace.lock", "999999").unwrap();

        let result = stop(path.clone());
        assert!(result.is_ok());
        assert!(!sandbox.exists("forge/furnace.lock"));
    }
}
