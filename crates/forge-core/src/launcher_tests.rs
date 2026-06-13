use crate::launcher::*;
use crate::test_utils::SERIAL_TEST;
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
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        assert!(verify_furnace_running_in_dir(temp_dir.path()));

        unsafe {
            std::env::remove_var("FORGE_MOCK_HEALTH_FAIL");
            std::env::remove_var("FORGE_MOCK_HEALTH_PASS");
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");
            std::env::remove_var("FORGE_CLI_VERSION_OVERRIDE");
            std::env::set_var("CARGO_MANIFEST_DIR", "mock");
            std::env::remove_var("FURNACE_PORT");
        }

        // Also test ensure_furnace_running_ext with existing lock
        let cmd = std::process::Command::new("false");
        let result = ensure_furnace_running_ext(temp_dir.path(), cmd, 10).await;

        unsafe {
            std::env::remove_var("CARGO_MANIFEST_DIR");
        }

        assert!(result.is_ok());
    }
}

mod when_ensuring_furnace_is_running {
    use super::*;

    #[tokio::test]
    async fn should_wait_for_lock_and_timeout_if_health_check_fails() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();
        unsafe {
            std::env::set_var("FORGE_MOCK_HEALTH_FAIL", "true");
            std::env::remove_var("FORGE_MOCK_HEALTH_PASS");
            std::env::set_var("CARGO_MANIFEST_DIR", "mock");
            std::env::remove_var("FURNACE_PORT");
        }

        let test_cmd = std::process::Command::new("true");
        // With iterations 0, it MUST fail if it reaches wait_for_lock.
        let result = ensure_furnace_running_ext(temp_dir.path(), test_cmd, 0).await;

        unsafe {
            std::env::remove_var("FORGE_MOCK_HEALTH_FAIL");
            std::env::remove_var("CARGO_MANIFEST_DIR");
        }

        let err = result.unwrap_err();
        assert!(err.to_string().contains("Timeout"));
    }

    #[tokio::test]
    async fn should_launch_furnace_if_not_running() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        unsafe {
            std::env::set_var("CARGO_MANIFEST_DIR", "mock");
            std::env::remove_var("FURNACE_PORT");
        }

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let result = ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10).await;

        unsafe {
            std::env::remove_var("CARGO_MANIFEST_DIR");
        }

        assert!(result.is_ok());
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[tokio::test]
    async fn should_timeout_if_start_takes_too_long() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let mut test_cmd = std::process::Command::new("sleep");
        test_cmd.arg("10");

        // Use 1 iteration = 100ms
        let result = ensure_furnace_running_ext(temp_dir.path(), test_cmd, 1).await;
        let err = result.unwrap_err();
        assert!(err.to_string().contains("Timeout"));
    }

    #[tokio::test]
    async fn should_fail_if_launch_process_exits_unexpectedly() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("exit 1");

        let result = ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10).await;
        let err = result.unwrap_err();
        assert!(err.to_string().contains("unexpectedly"));
    }

    #[tokio::test]
    async fn should_succeed_if_launch_process_exits_cleanly_after_lock_is_acquired() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        unsafe {
            std::env::set_var("CARGO_MANIFEST_DIR", "mock");
            std::env::remove_var("FURNACE_PORT");
        }

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd
            .arg("-c")
            .arg("touch forge/_runtime/furnace.lock && exit 0");

        let result = ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10).await;

        unsafe {
            std::env::remove_var("CARGO_MANIFEST_DIR");
        }

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_ok_immediately_if_mock_health_passes_idempotently() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "123").unwrap();

        unsafe {
            std::env::set_var("CARGO_MANIFEST_DIR", "mock");
            std::env::remove_var("FURNACE_PORT");
        }

        let result = ensure_furnace_running_in_dir(temp_dir.path()).await;

        unsafe {
            std::env::remove_var("CARGO_MANIFEST_DIR");
        }

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_restart_furnace_if_version_mismatch_is_detected() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();

        // 1. Create a running furnace with a mock version
        fs::write(forge_dir.join("_runtime/furnace.lock"), "999999").unwrap();

        // Mock environment
        unsafe {
            std::env::set_var("FORGE_MOCK_HEALTH_PASS", "true");
            std::env::set_var("FORGE_MOCK_FURNACE_VERSION", "0.1.0,0.2.0");
            std::env::set_var("FORGE_CLI_VERSION_OVERRIDE", "0.2.0");
        }

        // Test command that will touch the file representing a restart
        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        // Execute: it should detect version mismatch, delete lock, kill PID, restart and write new lock
        let result = ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10).await;

        // Cleanup
        unsafe {
            std::env::remove_var("FORGE_MOCK_HEALTH_PASS");
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");
            std::env::remove_var("FORGE_CLI_VERSION_OVERRIDE");
        }

        assert!(result.is_ok());
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }
}

mod when_checking_furnace_health {
    use super::*;

    #[tokio::test]
    async fn should_return_false_if_mocked_to_fail() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        unsafe {
            std::env::set_var("FORGE_MOCK_HEALTH_FAIL", "1");
        }
        assert!(!check_furnace_health().await);
        unsafe {
            std::env::remove_var("FORGE_MOCK_HEALTH_FAIL");
        }
    }

    #[tokio::test]
    async fn should_verify_coverage_via_dummy_server() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        // Test real HTTP branch by spawning a dummy server
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        unsafe {
            std::env::set_var("FURNACE_PORT", port.to_string());

            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok();
            if let Some(ref _dir) = manifest_dir {
                std::env::remove_var("CARGO_MANIFEST_DIR");
            }

            tokio::spawn(async move {
                if let Ok((mut stream, _)) = listener.accept() {
                    use std::io::Write;
                    let response = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
                    let _ = stream.write_all(response.as_bytes());
                }
            });

            std::env::set_var("FORGE_MOCK_HEALTH_PASS", "1");
            let health = check_furnace_health().await;

            if let Some(dir) = manifest_dir {
                std::env::set_var("CARGO_MANIFEST_DIR", dir);
            }
            std::env::remove_var("FURNACE_PORT");
            std::env::remove_var("FORGE_MOCK_HEALTH_PASS");

            assert!(health);
        }
    }

    #[tokio::test]
    async fn should_return_true_on_http_success() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let response = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        unsafe {
            std::env::set_var("FURNACE_PORT", port.to_string());
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok();
            if manifest_dir.is_some() {
                std::env::remove_var("CARGO_MANIFEST_DIR");
            }
            std::env::remove_var("FORGE_MOCK_HEALTH_PASS");
            std::env::remove_var("FORGE_MOCK_HEALTH_FAIL");

            let health = check_furnace_health().await;

            if let Some(ref dir) = manifest_dir {
                std::env::set_var("CARGO_MANIFEST_DIR", dir);
            }
            std::env::remove_var("FURNACE_PORT");

            assert!(health);
        }
    }

    #[tokio::test]
    async fn should_return_false_on_http_failure() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let response = "HTTP/1.1 500 Error\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        unsafe {
            std::env::set_var("FURNACE_PORT", port.to_string());
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok();
            if manifest_dir.is_some() {
                std::env::remove_var("CARGO_MANIFEST_DIR");
            }
            std::env::remove_var("FORGE_MOCK_HEALTH_PASS");
            std::env::remove_var("FORGE_MOCK_HEALTH_FAIL");

            let health = check_furnace_health().await;

            if let Some(ref dir) = manifest_dir {
                std::env::set_var("CARGO_MANIFEST_DIR", dir);
            }
            std::env::remove_var("FURNACE_PORT");

            assert!(!health);
        }
    }
}

mod when_getting_furnace_version {
    use super::*;

    #[tokio::test]
    async fn should_pop_first_version_from_mock_comma_list() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        unsafe {
            std::env::set_var("FORGE_MOCK_FURNACE_VERSION", "0.3.0,0.4.0");
        }
        let version = get_furnace_version(3000).await;
        assert_eq!(version, Some("0.3.0".to_string()));

        let remaining = std::env::var("FORGE_MOCK_FURNACE_VERSION").ok();
        assert_eq!(remaining, Some("0.4.0".to_string()));

        let version2 = get_furnace_version(3000).await;
        assert_eq!(version2, Some("0.4.0".to_string()));

        let remaining2 = std::env::var("FORGE_MOCK_FURNACE_VERSION").ok();
        assert!(remaining2.is_none());
    }

    #[tokio::test]
    async fn should_use_dev_package_version_if_in_dev_env() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        unsafe {
            std::env::set_var("CARGO_MANIFEST_DIR", "some_path");
            std::env::remove_var("FURNACE_PORT");
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");
        }

        let version = get_furnace_version(3000).await;
        assert_eq!(version, Some(env!("CARGO_PKG_VERSION").to_string()));
    }

    #[tokio::test]
    async fn should_attempt_network_call_and_fail_if_dev_env_has_active_port() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        unsafe {
            std::env::set_var("CARGO_MANIFEST_DIR", "some_path");
            std::env::set_var("FURNACE_PORT", "4000");
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");
        }

        // It should skip dev shortcut and attempt network call, which will fail here
        let version = get_furnace_version(3000).await;
        assert!(version.is_none());

        unsafe {
            std::env::remove_var("FURNACE_PORT");
        }
    }

    #[tokio::test]
    async fn should_return_version_on_http_success() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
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

        unsafe {
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok();
            if manifest_dir.is_some() {
                std::env::remove_var("CARGO_MANIFEST_DIR");
            }
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");

            let version = get_furnace_version(port).await;

            if let Some(ref dir) = manifest_dir {
                std::env::set_var("CARGO_MANIFEST_DIR", dir);
            }

            assert_eq!(version, Some("9.9.9".to_string()));
        }
    }

    #[tokio::test]
    async fn should_return_none_on_http_failure() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = [0; 1024];
                let _ = stream.read(&mut buf).await;
                let response = "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });

        unsafe {
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok();
            if manifest_dir.is_some() {
                std::env::remove_var("CARGO_MANIFEST_DIR");
            }
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");

            let version = get_furnace_version(port).await;

            if let Some(ref dir) = manifest_dir {
                std::env::set_var("CARGO_MANIFEST_DIR", dir);
            }

            assert!(version.is_none());
        }
    }

    #[tokio::test]
    async fn should_return_none_if_version_field_is_missing() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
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

        unsafe {
            let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").ok();
            if manifest_dir.is_some() {
                std::env::remove_var("CARGO_MANIFEST_DIR");
            }
            std::env::remove_var("FORGE_MOCK_FURNACE_VERSION");

            let version = get_furnace_version(port).await;

            if let Some(ref dir) = manifest_dir {
                std::env::set_var("CARGO_MANIFEST_DIR", dir);
            }

            assert!(version.is_none());
        }
    }
}

mod when_terminating_furnace {
    use super::*;

    #[tokio::test]
    async fn should_succeed_if_no_lock_file_exists() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        assert!(terminate_furnace(temp_dir.path()).await.is_ok());
    }

    #[tokio::test]
    async fn should_delete_lock_file_even_if_pid_is_invalid() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
        let _guard = SERIAL_TEST.lock().await.unwrap();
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
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        unsafe {
            std::env::remove_var("CARGO_MANIFEST_DIR");
            std::env::set_var("FURNACE_PORT", "3000");
        }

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

        let launcher = Launcher::new(mock_manager);

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        unsafe {
            std::env::remove_var("FURNACE_PORT");
        }

        assert!(result.is_ok());
        assert!(*terminated_called.lock().unwrap());
        assert!(temp_dir.path().join("forge/_runtime/furnace.lock").exists());
    }

    #[tokio::test]
    async fn should_fail_if_restarted_version_remains_mismatched() {
        let _guard = SERIAL_TEST.lock().await.unwrap();
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(forge_dir.join("_runtime")).unwrap();
        fs::write(forge_dir.join("_runtime/furnace.lock"), "1234").unwrap();

        unsafe {
            std::env::remove_var("CARGO_MANIFEST_DIR");
            std::env::set_var("FURNACE_PORT", "3000");
        }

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

        let launcher = Launcher::new(mock_manager);

        let mut test_cmd = std::process::Command::new("sh");
        test_cmd.arg("-c").arg("touch forge/_runtime/furnace.lock");

        let result = launcher
            .ensure_furnace_running_ext(temp_dir.path(), test_cmd, 10)
            .await;

        unsafe {
            std::env::remove_var("FURNACE_PORT");
        }

        let err = result.unwrap_err();
        assert!(err.to_string().contains("version is not aligned"));
        assert!(*terminated_called.lock().unwrap());
    }
}
