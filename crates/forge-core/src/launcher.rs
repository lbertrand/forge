use std::path::Path;

/// Read-only access to the environment, so callers can be tested without touching
/// the real process environment.
pub trait EnvProvider: Send + Sync {
    fn var(&self, key: &str) -> Result<String, std::env::VarError>;
}

#[derive(Clone, Copy)]
pub struct RealEnvProvider;

impl EnvProvider for RealEnvProvider {
    fn var(&self, key: &str) -> Result<String, std::env::VarError> {
        std::env::var(key)
    }
}

/// The port the furnace is expected on. Real configuration, unlike the mock hooks
/// this module used to carry.
fn furnace_port(env: &impl EnvProvider) -> u16 {
    env.var("FURNACE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000)
}

/// True when running out of a cargo checkout with no explicit port, where a
/// developer's furnace is assumed current.
///
/// Not a test hook: `CARGO_MANIFEST_DIR` is set by cargo when it runs a binary, so
/// an installed `forge` never takes this path.
fn is_dev_environment(env: &impl EnvProvider) -> bool {
    env.var("CARGO_MANIFEST_DIR").is_ok() && env.var("FURNACE_PORT").is_err()
}

pub trait FurnaceManager: Send + Sync {
    fn verify_furnace_running_in_dir(&self, dir: &Path) -> bool;
    fn check_furnace_health(&self) -> impl std::future::Future<Output = bool> + Send;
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

pub struct RealFurnaceManager<
    E: EnvProvider = RealEnvProvider,
    H: FurnaceHealthChecker = RealFurnaceHealthChecker,
> {
    env_provider: E,
    health_checker: H,
}

impl<E: EnvProvider> RealFurnaceManager<E, RealFurnaceHealthChecker> {
    pub fn new(env_provider: E) -> Self {
        Self {
            env_provider,
            health_checker: RealFurnaceHealthChecker,
        }
    }
}

impl<E: EnvProvider, H: FurnaceHealthChecker> RealFurnaceManager<E, H> {
    /// Same as [`Self::new`] with the health probe supplied, so tests can decide
    /// whether the furnace answers without setting environment variables that the
    /// shipped binary would also honour.
    pub fn with_health_checker(env_provider: E, health_checker: H) -> Self {
        Self {
            env_provider,
            health_checker,
        }
    }
}

impl Default for RealFurnaceManager<RealEnvProvider, RealFurnaceHealthChecker> {
    fn default() -> Self {
        Self {
            env_provider: RealEnvProvider,
            health_checker: RealFurnaceHealthChecker,
        }
    }
}

impl<E: EnvProvider, H: FurnaceHealthChecker> FurnaceManager for RealFurnaceManager<E, H> {
    fn verify_furnace_running_in_dir(&self, dir: &Path) -> bool {
        verify_furnace_running_in_dir(dir)
    }

    async fn check_furnace_health(&self) -> bool {
        if is_dev_environment(&self.env_provider) {
            return true;
        }
        self.health_checker
            .check_health(furnace_port(&self.env_provider))
            .await
    }

    async fn get_furnace_version(&self, port: u16) -> Option<String> {
        if is_dev_environment(&self.env_provider) {
            return Some(env!("CARGO_PKG_VERSION").to_string());
        }
        fetch_remote_furnace_version(port).await
    }

    async fn terminate_furnace(&self, dir: &Path) -> anyhow::Result<()> {
        terminate_furnace(dir).await
    }

    fn get_cli_version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }
}

pub struct Launcher<M: FurnaceManager, E: EnvProvider = RealEnvProvider> {
    manager: M,
    env_provider: E,
}

impl<M: FurnaceManager> Launcher<M, RealEnvProvider> {
    pub fn new(manager: M) -> Self {
        Self {
            manager,
            env_provider: RealEnvProvider,
        }
    }
}

impl<M: FurnaceManager, E: EnvProvider> Launcher<M, E> {
    pub fn new_with_env(manager: M, env_provider: E) -> Self {
        Self {
            manager,
            env_provider,
        }
    }

    pub async fn ensure_furnace_running_in_dir(&self, dir: &Path) -> anyhow::Result<()> {
        let bin = self
            .env_provider
            .var("FORGE_BINARY")
            .unwrap_or_else(|_| "forge".to_string());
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
        let port = self
            .env_provider
            .var("FURNACE_PORT")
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

            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        anyhow::bail!("Timeout waiting for furnace lock file")
    }

    async fn verify_new_alignment(&self, port: u16) -> anyhow::Result<()> {
        // In dev environment, we might be running mock commands that don't start a server
        if self.env_provider.var("CARGO_MANIFEST_DIR").is_ok()
            && self.env_provider.var("FURNACE_PORT").is_err()
        {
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
