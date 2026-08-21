use crate::launcher::*;
use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, Mutex};
use tempfile::tempdir;

#[derive(Clone)]
struct MockEnvProvider {
    vars: Arc<Mutex<HashMap<String, String>>>,
}

impl MockEnvProvider {
    fn new() -> Self {
        Self {
            vars: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Test-side setup only. `EnvProvider` itself is read-only: production code
    /// has no business writing to the environment.
    fn set_var(&self, key: &str, value: &str) {
        self.vars
            .lock()
            .unwrap()
            .insert(key.to_string(), value.to_string());
    }
}

impl EnvProvider for MockEnvProvider {
    fn var(&self, key: &str) -> Result<String, std::env::VarError> {
        self.vars
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or(std::env::VarError::NotPresent)
    }
}

mod when_verifying_furnace_status {
    use super::*;

    #[test]
    fn should_return_false_if_lock_file_is_missing() {
        let temp_dir = tempdir().unwrap();
        assert!(!verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[tokio::test]
    async fn should_return_true_if_lock_file_exists() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        assert!(verify_furnace_running_in_dir(temp_dir.path()));

        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "mock");

        let cmd = std::process::Command::new("false");
        let launcher = Launcher::new_with_env(RealFurnaceManager::new(env.clone()), env.clone());
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), cmd, 10)
            .await;

        assert!(result.is_ok());
    }
}

mod when_ensuring_furnace_is_running {
    use super::*;

    #[tokio::test]
    async fn should_wait_for_lock_and_timeout_if_health_check_fails() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        // An explicit port so this is not treated as a dev checkout, then an
        // unhealthy furnace supplied through the injected probe rather than an
        // environment variable.
        let env = MockEnvProvider::new();
        env.set_var("FURNACE_PORT", "59997");

        let manager = RealFurnaceManager::with_health_checker(
            env.clone(),
            MockFurnaceHealthChecker::new(false),
        );

        let test_cmd = std::process::Command::new("true");
        let launcher = Launcher::new_with_env(manager, env.clone());
        // With iterations 0, it MUST fail if it reaches wait_for_lock.
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 0)
            .await;

        let err = result.unwrap_err();
        assert!(err.to_string().contains("Timeout"));
    }

    #[tokio::test]
    async fn should_launch_furnace_if_not_running() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "mock");

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let launcher = Launcher::new_with_env(RealFurnaceManager::new(env.clone()), env.clone());
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        assert!(result.is_ok());
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[tokio::test]
    async fn should_timeout_if_start_takes_too_long() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let mut test_cmd = std::process::Command::new("sleep");
        test_cmd.arg("10");

        let env = MockEnvProvider::new();
        let launcher = Launcher::new_with_env(RealFurnaceManager::new(env.clone()), env.clone());
        // Use 1 iteration = 100ms
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 1)
            .await;
        let err = result.unwrap_err();
        assert!(err.to_string().contains("Timeout"));
    }

    #[tokio::test]
    async fn should_fail_if_launch_process_exits_unexpectedly() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("exit 1");

        let env = MockEnvProvider::new();
        let launcher = Launcher::new_with_env(RealFurnaceManager::new(env.clone()), env.clone());
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;
        let err = result.unwrap_err();
        assert!(err.to_string().contains("unexpectedly"));
    }

    #[tokio::test]
    async fn should_succeed_if_launch_process_exits_cleanly_after_lock_is_acquired() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "mock");

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd
            .arg("-c")
            .arg("touch forge/_runtime/furnace.lock && exit 0");

        let launcher = Launcher::new_with_env(RealFurnaceManager::new(env.clone()), env.clone());
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_ok_immediately_if_mock_health_passes_idempotently() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "123").unwrap();

        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "mock");

        let launcher = Launcher::new_with_env(RealFurnaceManager::new(env.clone()), env.clone());
        let result = launcher
            .ensure_furnace_running_in_dir(temp_dir.path())
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_restart_furnace_if_version_mismatch_is_detected() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        // 1. Create a running furnace with a mock version
        fs::write(forge_dir.join("_runtime/furnace.lock"), "999999").unwrap();

        // Mock environment
        let env = MockEnvProvider::new();
        // Health and reported versions come from the double, not from environment
        // variables that the shipped binary would also honour.
        let manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: true,
            versions: std::sync::Arc::new(std::sync::Mutex::new(vec![
                "0.1.0".to_string(),
                "0.2.0".to_string(),
            ])),
            cli_version: "0.2.0".to_string(),
            terminated_called: std::sync::Arc::new(std::sync::Mutex::new(false)),
        };

        // Test command that will touch the file representing a restart
        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let launcher = Launcher::new_with_env(manager, env.clone());
        // Execute: it should detect version mismatch, delete lock, kill PID, restart and write new lock
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        assert!(result.is_ok());
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[tokio::test]
    async fn should_fail_if_restarted_version_remains_mismatched_with_real_manager() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        // 1. Create a running furnace with a mock version
        fs::write(forge_dir.join("_runtime/furnace.lock"), "999999").unwrap();

        // Mock environment
        let env = MockEnvProvider::new();
        // Health and reported versions come from the double, not from environment
        // variables that the shipped binary would also honour.
        let manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: true,
            versions: std::sync::Arc::new(std::sync::Mutex::new(vec![
                "0.1.0".to_string(),
                "0.1.0".to_string(),
            ])),
            cli_version: "0.2.0".to_string(),
            terminated_called: std::sync::Arc::new(std::sync::Mutex::new(false)),
        };

        // Test command that will touch the file representing a restart
        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let launcher = Launcher::new_with_env(manager, env.clone());
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        let err = result.unwrap_err();
        assert!(err.to_string().contains("version is not aligned"));
    }

    #[tokio::test]
    async fn should_fail_if_version_retrieval_fails_after_launch() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        // 1. Create a running furnace with a mock version
        fs::write(forge_dir.join("_runtime/furnace.lock"), "999999").unwrap();

        // Mock environment
        let env = MockEnvProvider::new();
        env.set_var("FURNACE_PORT", "59998");
        // Health and reported versions come from the double, not from environment
        // variables that the shipped binary would also honour.
        let manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: true,
            versions: std::sync::Arc::new(std::sync::Mutex::new(vec![])),
            cli_version: "0.2.0".to_string(),
            terminated_called: std::sync::Arc::new(std::sync::Mutex::new(false)),
        };

        // Test command that will touch the file representing a restart
        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let launcher = Launcher::new_with_env(manager, env.clone());
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        let err = result.unwrap_err();
        assert!(err.to_string().contains("could not verify version"));
    }
}

mod when_checking_furnace_health {
    use super::*;

    #[tokio::test]
    async fn should_return_true_on_http_success() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let response = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        let env = MockEnvProvider::new();
        env.set_var("FURNACE_PORT", &port.to_string());
        let health = RealFurnaceManager::new(env.clone())
            .check_furnace_health()
            .await;

        assert!(health);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn should_return_false_on_http_failure() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let response = "HTTP/1.1 500 Error\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        let env = MockEnvProvider::new();
        env.set_var("FURNACE_PORT", &port.to_string());
        let health = RealFurnaceManager::new(env.clone())
            .check_furnace_health()
            .await;

        assert!(!health);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn should_return_true_on_dev_env_shortcut() {
        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "some_path");
        let health = RealFurnaceManager::new(env.clone())
            .check_furnace_health()
            .await;
        assert!(health);
    }
}

mod when_getting_furnace_version {
    use super::*;

    #[tokio::test]
    async fn should_use_dev_package_version_if_in_dev_env() {
        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "some_path");

        let version = RealFurnaceManager::new(env.clone())
            .get_furnace_version(3000)
            .await;
        assert_eq!(version, Some(env!("CARGO_PKG_VERSION").to_string()));
    }

    #[tokio::test]
    async fn should_attempt_network_call_and_fail_if_dev_env_has_active_port() {
        let env = MockEnvProvider::new();
        env.set_var("CARGO_MANIFEST_DIR", "some_path");
        env.set_var("FURNACE_PORT", "59999");

        // It should skip dev shortcut and attempt network call, which will fail here
        let version = RealFurnaceManager::new(env.clone())
            .get_furnace_version(10)
            .await;
        assert!(version.is_none());
    }

    #[tokio::test]
    async fn should_return_version_on_http_success() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let body = r#"{"result":{"serverInfo":{"version":"9.9.9"}}}"#;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        let env = MockEnvProvider::new();
        let version = RealFurnaceManager::new(env.clone())
            .get_furnace_version(port)
            .await;

        assert_eq!(version, Some("9.9.9".to_string()));
        let _ = handle.await;
    }

    #[tokio::test]
    async fn should_return_none_on_http_failure() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let response = "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        let env = MockEnvProvider::new();
        let version = RealFurnaceManager::new(env.clone())
            .get_furnace_version(port)
            .await;

        assert!(version.is_none());
        let _ = handle.await;
    }

    #[tokio::test]
    async fn should_return_none_if_version_field_is_missing() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let body = r#"{"result":{"serverInfo":{}}}"#;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        let env = MockEnvProvider::new();
        let version = RealFurnaceManager::new(env.clone())
            .get_furnace_version(port)
            .await;

        assert!(version.is_none());
        let _ = handle.await;
    }
}

mod when_terminating_furnace {
    use super::*;

    #[tokio::test]
    async fn should_succeed_if_no_lock_file_exists() {
        let temp_dir = tempdir().unwrap();
        assert!(terminate_furnace(temp_dir.path()).await.is_ok());
    }

    #[tokio::test]
    async fn should_delete_lock_file_even_if_pid_is_invalid() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let lock_file = forge_dir.join("_runtime/furnace.lock");
        fs::write(&lock_file, "abc").unwrap();
        assert!(terminate_furnace(temp_dir.path()).await.is_ok());
        assert!(!lock_file.exists());
    }

    #[tokio::test]
    async fn should_delete_lock_file_and_succeed_if_pid_is_valid() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let lock_file = forge_dir.join("_runtime/furnace.lock");
        fs::write(&lock_file, "999999").unwrap();
        assert!(terminate_furnace(temp_dir.path()).await.is_ok());
        assert!(!lock_file.exists());
    }
}

struct MockFurnaceManager {
    running: std::sync::Arc<std::sync::Mutex<bool>>,
    healthy: bool,
    versions: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    cli_version: String,
    terminated_called: std::sync::Arc<std::sync::Mutex<bool>>,
}

impl FurnaceManager for MockFurnaceManager {
    fn verify_furnace_running_in_dir(&self, dir: &std::path::Path) -> bool {
        dir.join("forge/_runtime/furnace.lock").exists()
    }

    async fn check_furnace_health(&self) -> bool {
        self.healthy
    }

    async fn get_furnace_version(&self, _port: u16) -> Option<String> {
        let mut vers = self.versions.lock().unwrap();
        if vers.is_empty() {
            None
        } else if vers.len() == 1 {
            Some(vers[0].clone())
        } else {
            Some(vers.remove(0))
        }
    }

    async fn terminate_furnace(&self, dir: &std::path::Path) -> anyhow::Result<()> {
        *self.terminated_called.lock().unwrap() = true;
        let lock_file = dir.join("forge/_runtime/furnace.lock");
        if lock_file.exists() {
            let _ = std::fs::remove_file(lock_file);
        }
        *self.running.lock().unwrap() = false;
        Ok(())
    }

    fn get_cli_version(&self) -> String {
        self.cli_version.clone()
    }
}

mod when_using_launcher_restart_with_mock_manager {
    use super::*;

    #[tokio::test]
    async fn should_restart_furnace_successfully() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        let env = MockEnvProvider::new();
        env.set_var("FURNACE_PORT", "3000");

        let versions = std::sync::Arc::new(std::sync::Mutex::new(vec![
            "0.1.0".to_string(),
            "0.2.0".to_string(),
        ]));
        let terminated_called = std::sync::Arc::new(std::sync::Mutex::new(false));

        let mock_manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: true,
            versions: versions.clone(),
            cli_version: "0.2.0".to_string(),
            terminated_called: terminated_called.clone(),
        };

        let launcher = Launcher::new_with_env(mock_manager, env.clone());

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        assert!(result.is_ok());
        assert!(*terminated_called.lock().unwrap());
        assert!(temp_dir.path().join("forge/_runtime/furnace.lock").exists());
    }

    #[tokio::test]
    async fn should_fail_if_restarted_version_remains_mismatched() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        let env = MockEnvProvider::new();
        env.set_var("FURNACE_PORT", "3000");

        let versions = std::sync::Arc::new(std::sync::Mutex::new(vec![
            "0.1.0".to_string(),
            "0.1.0".to_string(),
        ]));
        let terminated_called = std::sync::Arc::new(std::sync::Mutex::new(false));

        let mock_manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: true,
            versions: versions.clone(),
            cli_version: "0.2.0".to_string(),
            terminated_called: terminated_called.clone(),
        };

        let launcher = Launcher::new_with_env(mock_manager, env.clone());

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        let err = result.unwrap_err();
        assert!(err.to_string().contains("version is not aligned"));
        assert!(*terminated_called.lock().unwrap());
    }
}
