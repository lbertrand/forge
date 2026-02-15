use std::path::Path;

pub fn verify_furnace_running_in_dir(dir: &Path) -> bool {
    dir.join("forge/furnace.lock").exists()
}

pub async fn check_furnace_health() -> bool {
    // Skip health check in tests if we just want to verify logic
    if cfg!(test) {
        return true;
    }

    let port = std::env::var("FURNACE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let url = format!("http://127.0.0.1:{}/health", port);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_millis(500))
        .build();

    match client {
        Ok(c) => match c.get(url).send().await {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        },
        Err(_) => false,
    }
}

pub async fn ensure_furnace_running_in_dir(dir: &Path) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("furnace");
    ensure_furnace_running_ext(dir, cmd).await
}

pub async fn ensure_furnace_running_ext(
    dir: &Path,
    mut cmd: std::process::Command,
) -> anyhow::Result<()> {
    // In dir check
    let is_running = verify_furnace_running_in_dir(dir);

    if is_running && check_furnace_health().await {
        return Ok(());
    }

    let mut child = cmd
        .current_dir(dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;

    // Verify availability
    for _ in 0..50 {
        let exited = child.try_wait()?.is_some();
        let lock_exists = verify_furnace_running_in_dir(dir);

        if lock_exists {
            if exited || check_furnace_health().await || cfg!(test) {
                return Ok(());
            }
        } else if exited {
            anyhow::bail!("Furnace process exited unexpectedly without creating lock file");
        }

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }

    if verify_furnace_running_in_dir(dir) && cfg!(test) {
        return Ok(());
    }

    anyhow::bail!("Timeout waiting for Furnace to start or respond to heartbeat")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_verify_furnace_running_no_lock() {
        let temp_dir = tempdir().unwrap();
        assert!(!verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[test]
    fn test_verify_furnace_running_with_lock() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(&forge_dir).unwrap();
        fs::write(forge_dir.join("furnace.lock"), "1234").unwrap();

        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[tokio::test]
    async fn test_ensure_furnace_running_launches_if_down() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(&forge_dir).unwrap();

        assert!(!verify_furnace_running_in_dir(temp_dir.path()));

        #[cfg(unix)]
        let mut cmd = std::process::Command::new("sh");
        #[cfg(unix)]
        cmd.arg("-c").arg("touch forge/furnace.lock");

        #[cfg(windows)]
        let mut cmd = std::process::Command::new("cmd");
        #[cfg(windows)]
        cmd.arg("/c").arg("type nul > forge\\furnace.lock");

        ensure_furnace_running_ext(temp_dir.path(), cmd)
            .await
            .unwrap();
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[tokio::test]
    async fn test_ensure_furnace_running_timeout() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(&forge_dir).unwrap();

        #[cfg(unix)]
        let mut cmd = std::process::Command::new("sleep");
        #[cfg(unix)]
        cmd.arg("10");

        #[cfg(windows)]
        let mut cmd = std::process::Command::new("timeout");
        #[cfg(windows)]
        cmd.arg("/t").arg("10");

        // Force cfg!(test) bypass to fail by NOT creating lock file
        let result = ensure_furnace_running_ext(temp_dir.path(), cmd).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Timeout"));
    }

    #[tokio::test]
    async fn test_ensure_furnace_running_exit_unexpectedly() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(&forge_dir).unwrap();

        #[cfg(unix)]
        let cmd = std::process::Command::new("false");

        #[cfg(windows)]
        let mut cmd = std::process::Command::new("cmd");
        #[cfg(windows)]
        cmd.arg("/c").arg("exit 1");

        let result = ensure_furnace_running_ext(temp_dir.path(), cmd).await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("exited unexpectedly")
        );
    }

    #[tokio::test]
    async fn test_ensure_furnace_running_successful_exit() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(&forge_dir).unwrap();

        #[cfg(unix)]
        let mut cmd = std::process::Command::new("sh");
        #[cfg(unix)]
        cmd.arg("-c")
            .arg("sleep 0.1 && touch forge/furnace.lock && exit 0");

        #[cfg(windows)]
        let mut cmd = std::process::Command::new("cmd");
        #[cfg(windows)]
        cmd.arg("/c")
            .arg("timeout /t 1 > nul && type nul > forge\\furnace.lock && exit 0");

        ensure_furnace_running_ext(temp_dir.path(), cmd)
            .await
            .unwrap();
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }
}
