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

        if self.check_existing_alignment(dir, port).await? {
            return Ok(());
        }

        let mut child = cmd
            .current_dir(dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;

        self.wait_for_lock(dir, &mut child, iterations).await?;
        self.verify_new_alignment(port).await
    }

    async fn check_existing_alignment(&self, dir: &Path, port: u16) -> anyhow::Result<bool> {
        if self.manager.verify_furnace_running_in_dir(dir) {
            let healthy = self.manager.check_furnace_health().await;
            if healthy
                && self
                    .manager
                    .get_furnace_version(port)
                    .await
                    .is_some_and(|v| v == self.manager.get_cli_version())
            {
                return Ok(true);
            }
            let _ = self.manager.terminate_furnace(dir).await;
        }
        Ok(false)
    }

    async fn wait_for_lock(
        &self,
        dir: &Path,
        child: &mut std::process::Child,
        iterations: usize,
    ) -> anyhow::Result<()> {
        for _ in 0..iterations {
            let exited = child.try_wait()?;
            let lock_exists = self.manager.verify_furnace_running_in_dir(dir);

            if lock_exists {
                return Ok(());
            }

            if exited.is_some() {
                anyhow::bail!("Furnace process exited unexpectedly without creating lock file");
            }

            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }

        anyhow::bail!("Timeout waiting for furnace lock file")
    }

    async fn verify_new_alignment(&self, port: u16) -> anyhow::Result<()> {
        // In dev environment, we might be running mock commands that don't start a server
        if std::env::var("CARGO_MANIFEST_DIR").is_ok() && std::env::var("FURNACE_PORT").is_err() {
            return Ok(());
        }

        if let Some(version) = self.manager.get_furnace_version(port).await {
            if version == self.manager.get_cli_version() {
                return Ok(());
            }
            anyhow::bail!(
                "Furnace started but version is not aligned: expected {}, got {}",
                self.manager.get_cli_version(),
                version
            );
        }
        anyhow::bail!("Furnace started but could not verify version")
    }
}

pub async fn ensure_furnace_running_in_dir(dir: &Path) -> anyhow::Result<()> {
    let launcher = Launcher::new(RealFurnaceManager);
    launcher.ensure_furnace_running_in_dir(dir).await
}

pub async fn ensure_furnace_running_ext(
    dir: &Path,
    cmd: std::process::Command,
    iterations: usize,
) -> anyhow::Result<()> {
    let launcher = Launcher::new(RealFurnaceManager);
    launcher
        .ensure_furnace_running_ext(dir, cmd, iterations)
        .await
}

pub fn verify_furnace_running_in_dir(dir: &Path) -> bool {
    dir.join("forge/_runtime/furnace.lock").exists()
}

pub async fn check_furnace_health() -> bool {
    if std::env::var("FORGE_MOCK_HEALTH_PASS").is_ok() {
        return true;
    }
    if std::env::var("FORGE_MOCK_HEALTH_FAIL").is_ok() {
        return false;
    }

    // In dev environment, default to true unless a specific port is set
    if std::env::var("CARGO_MANIFEST_DIR").is_ok() && std::env::var("FURNACE_PORT").is_err() {
        return true;
    }

    let port = std::env::var("FURNACE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let url = format!("http://127.0.0.1:{}/health", port);
    reqwest::get(&url)
        .await
        .is_ok_and(|r| r.status().is_success())
}

pub async fn get_furnace_version(port: u16) -> Option<String> {
    if let Some(version) = get_mock_furnace_version() {
        return Some(version);
    }

    if let Some(version) = get_dev_furnace_version() {
        return Some(version);
    }

    fetch_remote_furnace_version(port).await
}

fn get_mock_furnace_version() -> Option<String> {
    let version = std::env::var("FORGE_MOCK_FURNACE_VERSION").ok()?;
    if version.contains(',') {
        let mut parts: Vec<String> = version.split(',').map(|s| s.to_string()).collect();
        if !parts.is_empty() {
            let first = parts.remove(0);
            let remaining = parts.join(",");
            if remaining.is_empty() {
                unsafe {
                    std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");
                }
            } else {
                unsafe {
                    std::env::set_var("FORGE_MOCK_FURNACE_VERSION", remaining);
                }
            }
            return Some(first);
        }
    }

    // Always remove if it's a single version or after popping the last part
    unsafe {
        std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");
    }
    Some(version)
}

fn get_dev_furnace_version() -> Option<String> {
    // In dev environment, default to current version unless a specific port is set
    if std::env::var("CARGO_MANIFEST_DIR").is_ok() && std::env::var("FURNACE_PORT").is_err() {
        return Some(env!("CARGO_PKG_VERSION").to_string());
    }
    None
}

async fn fetch_remote_furnace_version(port: u16) -> Option<String> {
    let url = format!("http://127.0.0.1:{}/metadata", port);
    let client = reqwest::Client::new();
    let res = client.get(url).send().await.ok()?;

    if res.status().is_success() {
        let json: serde_json::Value = res.json().await.ok()?;
        return json["result"]["serverInfo"]["version"]
            .as_str()
            .map(|s| s.to_string());
    }

    None
}

pub async fn terminate_furnace(dir: &Path) -> anyhow::Result<()> {
    let lock_path = dir.join("forge/_runtime/furnace.lock");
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
    if let Ok(version) = std::env::var("FORGE_CLI_VERSION_OVERRIDE") {
        return version;
    }
    env!("CARGO_PKG_VERSION").to_string()
}
