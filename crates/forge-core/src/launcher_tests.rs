use crate::launcher::*;
use std::fs;
use tempfile::tempdir;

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

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: true,
        };

        let cmd = std::process::Command::new("false");
        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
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
        let config = LauncherConfig {
            port: 59997,
            assume_aligned: false,
        };

        let manager = RealFurnaceManager::with_health_checker(MockFurnaceHealthChecker::new(false));

        let test_cmd = std::process::Command::new("true");
        let launcher = Launcher::with_config(manager, config);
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

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: true,
        };

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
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

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: false,
        };
        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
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

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: false,
        };
        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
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

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: true,
        };

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd
            .arg("-c")
            .arg("touch forge/_runtime/furnace.lock && exit 0");

        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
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

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: true,
        };

        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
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
        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: false,
        };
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

        let launcher = Launcher::with_config(manager, config);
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
        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: false,
        };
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

        let launcher = Launcher::with_config(manager, config);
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
        let config = LauncherConfig {
            port: 59998,
            assume_aligned: false,
        };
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

        let launcher = Launcher::with_config(manager, config);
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

        let config = LauncherConfig {
            port,
            assume_aligned: false,
        };
        let health = RealFurnaceManager::new()
            .check_furnace_health(config.port)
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

        let config = LauncherConfig {
            port,
            assume_aligned: false,
        };
        let health = RealFurnaceManager::new()
            .check_furnace_health(config.port)
            .await;

        assert!(!health);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn should_return_true_on_dev_env_shortcut() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        let config = LauncherConfig {
            port: DEFAULT_FURNACE_PORT,
            assume_aligned: true,
        };
        let launcher = Launcher::with_config(RealFurnaceManager::new(), config);
        let cmd = std::process::Command::new("false");
        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), cmd, 10)
            .await;
        assert!(result.is_ok());
    }
}

mod when_getting_furnace_version {
    use super::*;

    #[tokio::test]
    async fn should_return_none_when_no_server_answers() {
        // It should skip dev shortcut and attempt network call, which will fail here
        let version = RealFurnaceManager::new().get_furnace_version(10).await;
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

        let version = RealFurnaceManager::new().get_furnace_version(port).await;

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

        let version = RealFurnaceManager::new().get_furnace_version(port).await;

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

        let version = RealFurnaceManager::new().get_furnace_version(port).await;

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

    async fn check_furnace_health(&self, _port: u16) -> bool {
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

        let config = LauncherConfig {
            port: 3000,
            assume_aligned: false,
        };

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

        let launcher = Launcher::with_config(mock_manager, config);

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

        let config = LauncherConfig {
            port: 3000,
            assume_aligned: false,
        };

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

        let launcher = Launcher::with_config(mock_manager, config);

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

mod when_assuming_alignment {
    use super::*;

    /// `assume_aligned` is what a cargo checkout gets: an existing furnace is
    /// taken as current without probing. Previously this was decided by reading
    /// CARGO_MANIFEST_DIR deep inside the manager; it is now a plain flag, so it
    /// can be asserted directly.
    ///
    /// The double reports unhealthy and a mismatched version, so reaching either
    /// probe would fail the run. Succeeding proves both were skipped.
    #[tokio::test]
    async fn should_accept_a_running_furnace_without_probing_it() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        let terminated = std::sync::Arc::new(std::sync::Mutex::new(false));
        let manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: false,
            versions: std::sync::Arc::new(std::sync::Mutex::new(vec!["9.9.9".to_string()])),
            cli_version: "0.2.0".to_string(),
            terminated_called: terminated.clone(),
        };

        let launcher = Launcher::with_config(
            manager,
            LauncherConfig {
                port: DEFAULT_FURNACE_PORT,
                assume_aligned: true,
            },
        );

        // `false` would spawn a process; reaching it at all would be the bug.
        let cmd = std::process::Command::new("false");
        launcher
            .ensure_furnace_running_ext(temp_dir.path(), cmd, 1)
            .await
            .expect("an assumed-aligned furnace must be accepted as is");

        assert!(
            !*terminated.lock().unwrap(),
            "the furnace must not be torn down when alignment is assumed"
        );
    }

    /// Without the flag the probes run, and an unhealthy furnace is replaced.
    #[tokio::test]
    async fn should_probe_and_replace_when_not_assuming_alignment() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        let terminated = std::sync::Arc::new(std::sync::Mutex::new(false));
        let manager = MockFurnaceManager {
            running: std::sync::Arc::new(std::sync::Mutex::new(true)),
            healthy: false,
            versions: std::sync::Arc::new(std::sync::Mutex::new(vec!["0.2.0".to_string()])),
            cli_version: "0.2.0".to_string(),
            terminated_called: terminated.clone(),
        };

        let launcher = Launcher::with_config(
            manager,
            LauncherConfig {
                port: DEFAULT_FURNACE_PORT,
                assume_aligned: false,
            },
        );

        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let _ = launcher
            .ensure_furnace_running_ext(temp_dir.path(), cmd, 10)
            .await;

        assert!(
            *terminated.lock().unwrap(),
            "an unhealthy furnace must be torn down before relaunching"
        );
    }
}
