use forge_core::test_utils::SERIAL_TEST;
use tempfile::tempdir;
use std::fs;
use std::path::Path;
use crate::commands::work::worker::executor::{SandboxedExecutor, AgentExecutor, SpawnConfig};
use crate::commands::work::worker::tests::{setup_mock_cli, create_test_config};

#[tokio::test]
async fn test_sandbox_prevents_unauthorized_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    // Create a mock CLI that tries to write to a sensitive path
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");
    
    let script = r#"#!/bin/sh
touch /private/var/tmp/sandbox_violation_test 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Unauthorized write succeeded!"
    exit 0
else
    echo "SUCCESS: Unauthorized write blocked."
    exit 1
fi
"#;
    fs::write(&bin_path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&bin_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&bin_path, perms).unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &bin_path);
        std::env::set_var("FORGE_FORCE_CLI", "gemini");
    }

    // Setup minimal registry structure
    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    ).unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    
    // We expect the script to exit with 1 because the touch should be blocked
    assert!(result.is_ok());
    assert!(!result.unwrap().success(), "The script should have failed its write attempt");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

#[tokio::test]
async fn test_sandbox_prevents_network_leak() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    // Create a mock CLI that tries to connect to the network
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");
    
    // Using a non-existent local IP or google.com
    let script = r#"#!/bin/sh
# Try to reach an external IP on port 80 (blocked)
nc -z -w 1 8.8.8.8 80 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Network access succeeded!"
    exit 0
else
    echo "SUCCESS: Network access blocked."
    exit 1
fi
"#;
    fs::write(&bin_path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&bin_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&bin_path, perms).unwrap();
    }

    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &bin_path);
        std::env::set_var("FORGE_FORCE_CLI", "gemini");
    }

    // Setup minimal registry structure
    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    ).unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let process = executor.start(config).await.unwrap();
    let result = process.exit_status.await.unwrap();
    
    // We expect the script to exit with 1 because the network access should be blocked
    assert!(result.is_ok());
    assert!(!result.unwrap().success(), "The script should have failed its network attempt");

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
    }
}

fn create_test_config<'a>(path: &'a Path, gid: &'a str) -> SpawnConfig<'a> {
    SpawnConfig {
        project_root: path,
        workspace_path: path,
        task_id: Some("T05"),
        blueprint_id: Some("B001"),
        specification_id: Some("S0008"),
        global_id: Some(gid),
        persona_name: "smith",
        is_interactive: false,
        extra_instruction: None,
        timeout_minutes: None,
    }
}
