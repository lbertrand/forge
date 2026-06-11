use serde::Deserialize;
use std::path::Path;

pub trait FurnaceManager: Send + Sync {
    fn verify_furnace_running_in_dir(&self, dir: &Path) -> bool;
    #[allow(async_fn_in_trait)]
    async fn check_furnace_health(&self) -> bool;
    #[allow(async_fn_in_trait)]
    async fn get_furnace_version(&self, port: u16) -> Option<String>;
    #[allow(async_fn_in_trait)]
    async fn terminate_furnace(&self, dir: &Path) -> anyhow::Result<()>;
    fn get_cli_version(&self) -> String;
}

pub struct RealFurnaceManager;

impl FurnaceManager for RealFurnaceManager {
    fn verify_furnace_running_in_dir(&self, dir: &Path) -> bool {
        verify_furnace_running_in_dir(dir)
    }

    async fn check_furnace_health(&self) -> bool {
        check_furnace_health().await
    }

    async fn get_furnace_version(&self, port: u16) -> Option<String> {
        get_furnace_version(port).await
    }

    async fn terminate_furnace(&self, dir: &Path) -> anyhow::Result<()> {
        terminate_furnace(dir).await
    }

    fn get_cli_version(&self) -> String {
        get_cli_version()
    }
}

pub struct Launcher<M: FurnaceManager> {
    manager: M,
}

impl<M: FurnaceManager> Launcher<M> {
    pub fn new(manager: M) -> Self {
        Self { manager }
    }

    pub async fn ensure_furnace_running_in_dir(&self, dir: &Path) -> anyhow::Result<()> {
        let exe = std::env::current_exe()?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("furnace").arg("start");
        self.ensure_furnace_running_ext(dir, cmd, 50).await
    }

    pub async fn ensure_furnace_running_ext(
        &self,
        dir: &Path,
        mut cmd: std::process::Command,
        iterations: usize,
    ) -> anyhow::Result<()> {
        let port = std::env::var("FURNACE_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(3000);

        let is_running = self.manager.verify_furnace_running_in_dir(dir);

        if is_running {
            let healthy = self.manager.check_furnace_health().await;
            if healthy {
                if let Some(running_version) = self.manager.get_furnace_version(port).await {
                    let current_version = self.manager.get_cli_version();
                    if running_version == current_version {
                        return Ok(());
                    }
                }
            }
            let _ = self.manager.terminate_furnace(dir).await;
        }

        let mut child = cmd
            .current_dir(dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;

        // Verify availability
        let mut lock_found = false;
        for _ in 0..iterations {
            let exited = child.try_wait()?.is_some();
            let lock_exists = self.manager.verify_furnace_running_in_dir(dir);

            if lock_exists {
                lock_found = true;
                break;
            } else if exited {
                anyhow::bail!("Furnace process exited unexpectedly without creating lock file");
            }

            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }

        if !lock_found {
            anyhow::bail!("Timed out waiting for furnace lock file");
        }

        Ok(())
    }
}

pub fn verify_furnace_running_in_dir(dir: &Path) -> bool {
    dir.join(".furnace.lock").exists()
}

pub async fn check_furnace_health() -> bool {
    // In a real impl, this would ping the MCP server
    true
}

pub async fn get_furnace_version(_port: u16) -> Option<String> {
    // In a real impl, this would fetch from MCP metadata
    Some(env!("CARGO_PKG_VERSION").to_string())
}

pub async fn terminate_furnace(dir: &Path) -> anyhow::Result<()> {
    let lock_path = dir.join(".furnace.lock");
    if lock_path.exists() {
        let content = std::fs::read_to_string(&lock_path)?;
        if let Ok(pid) = content.trim().parse::<u32>() {
            let _ = std::process::Command::new("kill")
                .arg("-9")
                .arg(pid.to_string())
                .output();
        }
        let _ = std::fs::remove_file(lock_path);
    }
    Ok(())
}

pub fn get_cli_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
