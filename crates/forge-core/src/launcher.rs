use std::path::Path;

/// The port the furnace listens on. Matches the server's own default in
/// `commands::furnace`, which binds `0.0.0.0:3000` unless given `--addr`.
pub const DEFAULT_FURNACE_PORT: u16 = 3000;

/// How the launcher should behave, decided once by the caller rather than read
/// from the environment on every query.
#[derive(Clone, Copy, Debug)]
pub struct LauncherConfig {
    /// Where to probe for a running furnace.
    pub port: u16,
    /// Skip the health and version probes and treat an existing furnace as
    /// current. True when running out of a cargo checkout, where the developer's
    /// furnace is assumed to match the binary they just built.
    pub assume_aligned: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: false,
        }
    }
}

impl LauncherConfig {
    /// Reads the process environment. This is the module's only impure input, kept
    /// at the edge so everything below it is decided by plain values.
    ///
    /// `CARGO_MANIFEST_DIR` is set by cargo when it runs a binary, so an installed
    /// `forge` never assumes alignment.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: std::env::var("CARGO_MANIFEST_DIR").is_ok(),
        }
    }
}

pub trait FurnaceManager: Send + Sync {
    fn verify_furnace_running_in_dir(&self, dir: &Path) -> bool;
    fn check_furnace_health(&self, port: u16) -> impl std::future::Future<Output = bool> + Send;
    fn get_furnace_version(
        &self,
        port: u16,
    ) -> impl std::future::Future<Output = Option<String>> + Send;
    fn terminate_furnace(
        &self,
        dir: &Path,
    ) -> impl std::future::Future<Output = anyhow::Result<()>> + Send;
    fn get_cli_version(&self) -> String;
}

pub struct RealFurnaceManager<H: FurnaceHealthChecker = RealFurnaceHealthChecker> {
    health_checker: H,
}

impl RealFurnaceManager<RealFurnaceHealthChecker> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            health_checker: RealFurnaceHealthChecker,
        }
    }
}

impl<H: FurnaceHealthChecker> RealFurnaceManager<H> {
    /// Same as [`Self::new`] with the health probe supplied, so tests can decide
    /// whether the furnace answers.
    pub fn with_health_checker(health_checker: H) -> Self {
        Self { health_checker }
    }
}

impl Default for RealFurnaceManager<RealFurnaceHealthChecker> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: FurnaceHealthChecker> FurnaceManager for RealFurnaceManager<H> {
    fn verify_furnace_running_in_dir(&self, dir: &Path) -> bool {
        verify_furnace_running_in_dir(dir)
    }

    async fn check_furnace_health(&self, port: u16) -> bool {
        self.health_checker.check_health(port).await
    }

    async fn get_furnace_version(&self, port: u16) -> Option<String> {
        fetch_remote_furnace_version(port).await
    }

    async fn terminate_furnace(&self, dir: &Path) -> anyhow::Result<()> {
        terminate_furnace(dir).await
    }

    fn get_cli_version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }
}

pub struct Launcher<M: FurnaceManager> {
    manager: M,
    config: LauncherConfig,
}

impl<M: FurnaceManager> Launcher<M> {
    /// Builds a launcher configured from the environment.
    pub fn new(manager: M) -> Self {
        Self {
            manager,
            config: LauncherConfig::from_env(),
        }
    }

    /// Builds a launcher with the configuration supplied, so tests need not set
    /// environment variables that the shipped binary would also read.
    pub fn with_config(manager: M, config: LauncherConfig) -> Self {
        Self { manager, config }
    }

    pub async fn ensure_furnace_running_in_dir(&self, dir: &Path) -> anyhow::Result<()> {
        // The running executable, not `forge` from PATH: the whole point of the
        // checks below is version alignment, and PATH may hold a different build.
        let bin = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("forge"));
        let mut cmd = std::process::Command::new(bin);
        cmd.arg("furnace").arg("start");
        self.ensure_furnace_running_ext(dir, cmd, 50).await
    }

    pub async fn ensure_furnace_running_ext(
        &self,
        dir: &Path,
        mut cmd: std::process::Command,
        iterations: usize,
    ) -> anyhow::Result<()> {
        if self.check_existing_alignment(dir, self.config.port).await? {
            return Ok(());
        }

        let mut child = cmd
            .current_dir(dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;

        self.wait_for_lock(dir, &mut child, iterations).await?;
        self.verify_new_alignment(self.config.port).await
    }

    async fn check_existing_alignment(&self, dir: &Path, port: u16) -> anyhow::Result<bool> {
        if self.manager.verify_furnace_running_in_dir(dir) {
            if self.config.assume_aligned {
                return Ok(true);
            }

            let healthy = self.manager.check_furnace_health(port).await;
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

            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        anyhow::bail!("Timeout waiting for furnace lock file")
    }

    async fn verify_new_alignment(&self, port: u16) -> anyhow::Result<()> {
        // A dev checkout may be running a command that never starts a server.
        if self.config.assume_aligned {
            return Ok(());
        }

        for _ in 0..50 {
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
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        anyhow::bail!("Furnace started but could not verify version")
    }
}

pub trait FurnaceLauncher: Send + Sync {
    fn ensure_running<'a>(
        &'a self,
        dir: &'a Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>>;
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RealFurnaceLauncher;

impl FurnaceLauncher for RealFurnaceLauncher {
    fn ensure_running<'a>(
        &'a self,
        dir: &'a Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let _ = ensure_furnace_running_in_dir(dir).await;
            Ok(())
        })
    }
}

/// Launcher that does nothing. Only tests want this; production always launches
/// the furnace for real.
#[cfg(any(test, feature = "test-support"))]
#[derive(Clone, Copy, Default, Debug)]
pub struct NoopFurnaceLauncher;

#[cfg(any(test, feature = "test-support"))]
impl FurnaceLauncher for NoopFurnaceLauncher {
    fn ensure_running<'a>(
        &'a self,
        _dir: &'a Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>> {
        Box::pin(async move { Ok(()) })
    }
}

pub trait FurnaceHealthChecker: Send + Sync {
    fn check_health<'a>(
        &'a self,
        port: u16,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>>;
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RealFurnaceHealthChecker;

impl FurnaceHealthChecker for RealFurnaceHealthChecker {
    fn check_health<'a>(
        &'a self,
        port: u16,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
        Box::pin(async move {
            let url = format!("http://127.0.0.1:{port}/health");
            reqwest::get(&url)
                .await
                .is_ok_and(|r| r.status().is_success())
        })
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct MockFurnaceHealthChecker {
    pub healthy: bool,
}

#[cfg(test)]
impl MockFurnaceHealthChecker {
    pub fn new(healthy: bool) -> Self {
        Self { healthy }
    }
}

#[cfg(test)]
impl FurnaceHealthChecker for MockFurnaceHealthChecker {
    fn check_health<'a>(
        &'a self,
        _port: u16,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
        let healthy = self.healthy;
        Box::pin(async move { healthy })
    }
}

pub async fn ensure_furnace_running_in_dir(dir: &Path) -> anyhow::Result<()> {
    let launcher = Launcher::new(RealFurnaceManager::default());
    launcher.ensure_furnace_running_in_dir(dir).await
}

pub async fn ensure_furnace_running_ext(
    dir: &Path,
    cmd: std::process::Command,
    iterations: usize,
) -> anyhow::Result<()> {
    let launcher = Launcher::new(RealFurnaceManager::default());
    launcher
        .ensure_furnace_running_ext(dir, cmd, iterations)
        .await
}

pub fn verify_furnace_running_in_dir(dir: &Path) -> bool {
    dir.join("forge/_runtime/furnace.lock").exists()
}

async fn fetch_remote_furnace_version(port: u16) -> Option<String> {
    let url = format!("http://127.0.0.1:{port}/metadata");
    let client = reqwest::Client::new();
    let res = client.get(url).send().await.ok()?;

    if res.status().is_success() {
        let json: serde_json::Value = res.json().await.ok()?;
        return json["result"]["serverInfo"]["version"]
            .as_str()
            .map(std::string::ToString::to_string);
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

#[cfg(test)]
mod trait_tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_real_furnace_health_checker_returns_false_on_closed_port() {
        let checker = RealFurnaceHealthChecker;
        // Port 59999 is unused, check_health should return false without panicking
        let healthy = checker.check_health(59999).await;
        assert!(!healthy);
    }

    #[tokio::test]
    async fn test_mock_furnace_health_checker_returns_configured_state() {
        let healthy_checker = MockFurnaceHealthChecker::new(true);
        assert!(healthy_checker.check_health(3000).await);

        let unhealthy_checker = MockFurnaceHealthChecker::new(false);
        assert!(!unhealthy_checker.check_health(3000).await);
    }

    #[tokio::test]
    async fn test_real_furnace_launcher_handles_missing_binary_gracefully() {
        let temp = tempdir().unwrap();
        let launcher = Launcher::new(RealFurnaceManager::default());
        let cmd = std::process::Command::new("nonexistent-forge-binary-xyz");
        let res = launcher
            .ensure_furnace_running_ext(temp.path(), cmd, 1)
            .await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn test_noop_furnace_launcher_succeeds_immediately() {
        let temp = tempdir().unwrap();
        let launcher = NoopFurnaceLauncher;
        let res = launcher.ensure_running(temp.path()).await;
        assert!(res.is_ok());
    }
}
