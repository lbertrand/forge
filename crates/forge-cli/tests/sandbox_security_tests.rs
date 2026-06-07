use forge_cli::commands::work::worker::executor::{AgentExecutor, SandboxedExecutor, SpawnConfig};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

#[tokio::test]
async fn test_sandbox_prevents_unauthorized_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
TARGET_FILE="$HOME/sandbox_violation_test"
echo "DEBUG: HOME=$HOME"
echo "DEBUG: TARGET=$TARGET_FILE"
touch "$TARGET_FILE" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Unauthorized write succeeded!"
    ls -l "$TARGET_FILE"
    rm "$TARGET_FILE" 2>/dev/null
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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stderr = process.stderr.take().unwrap();
    let mut stdout_buf = String::new();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("SKIPPING enforcement check: Nested sandboxing blocked by environment.");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its write attempt. Stdout: {}",
            stdout_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message in stdout: {}",
            stdout_buf
        );
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_prevents_network_leak() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stderr = process.stderr.take().unwrap();
    let mut stdout_buf = String::new();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("SKIPPING enforcement check: Nested sandboxing blocked by environment.");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its network attempt. Stdout: {}",
            stdout_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message in stdout: {}",
            stdout_buf
        );
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_prevents_tmp_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
touch "/tmp/sandbox_tmp_violation_test" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Unauthorized /tmp write succeeded!"
    rm "/tmp/sandbox_tmp_violation_test" 2>/dev/null
    exit 0
else
    echo "SUCCESS: Unauthorized /tmp write blocked."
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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stderr = process.stderr.take().unwrap();
    let mut stdout_buf = String::new();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("SKIPPING enforcement check: Nested sandboxing blocked by environment.");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its write attempt to /tmp. Stdout: {}",
            stdout_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message in stdout: {}",
            stdout_buf
        );
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_recursive_kill() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let child_output = path.join("child_heartbeat");
    let script = format!(
        r#"#!/bin/sh
(while true; do echo "alive" >> "{}"; sleep 0.1; done) >/dev/null 2>&1 &
echo $! > "{}"
sleep 0.5
exit 0
"#,
        child_output.display(),
        path.join("child_pid").display()
    );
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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let pgid = process.pgid.expect("Should have a PGID");

    let mut stderr = process.stderr.take().unwrap();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("SKIPPING recursive kill check: Nested sandboxing blocked by environment.");
    } else {
        assert!(
            res.is_ok() && res.as_ref().unwrap().success(),
            "Main script failed: {:?}. Stderr: {}",
            res,
            stderr_buf
        );

        forge_core::process_manager::ProcessManager::kill_group(pgid).unwrap();
        tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;

        let child_pid_path = path.join("child_pid");
        assert!(child_pid_path.exists());
        let child_pid_str = fs::read_to_string(&child_pid_path).unwrap();
        let child_pid: i32 = child_pid_str.trim().parse().unwrap();

        #[cfg(unix)]
        {
            let status = std::process::Command::new("kill")
                .arg("-0")
                .arg(child_pid.to_string())
                .status()
                .unwrap();
            assert!(!status.success());
        }
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_permits_cwd_metadata() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    // Test script that runs 'pwd' and exits. If metadata read is blocked, pwd/cwd fails.
    let script = r#"#!/bin/sh
CURRENT_DIR=$(pwd)
if [ -n "$CURRENT_DIR" ]; then
    echo "SUCCESS: CWD discovered: $CURRENT_DIR"
    exit 0
else
    echo "FAILURE: Could not discover CWD"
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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stdout_buf = String::new();

    let res = process.exit_status.await.unwrap();
    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;

    if stdout_buf.is_empty() {
        // Stderr capture for debugging
        let mut stderr = process.stderr.take().unwrap();
        let mut stderr_buf = String::new();
        let _ = stderr.read_to_string(&mut stderr_buf).await;
        if stderr_buf.contains("sandbox_apply: Operation not permitted") {
            println!("SKIPPING metadata check: Nested sandboxing blocked by environment.");
            return;
        }
    }

    assert!(
        res.is_ok() && res.unwrap().success(),
        "Process failed. Stdout: {}",
        stdout_buf
    );
    assert!(
        stdout_buf.contains("SUCCESS"),
        "Expected success message: {}",
        stdout_buf
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_permits_auth_discovery() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    // Create a mock token in the whitelisted ~/.gemini folder
    let home = std::env::var("HOME").unwrap();
    let gemini_config = Path::new(&home).join(".gemini");
    fs::create_dir_all(&gemini_config).unwrap();
    let token_path = gemini_config.join("test_token.json");
    fs::write(&token_path, "MOCK_TOKEN").unwrap();

    // Test script that tries to read the token
    let script = format!(
        r#"#!/bin/sh
if [ -f "{}" ]; then
    echo "SUCCESS: Found token in ~/.gemini"
    exit 0
else
    echo "FAILURE: Could not read token in ~/.gemini"
    exit 1
fi
"#,
        token_path.display()
    );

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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stdout_buf = String::new();

    let res = process.exit_status.await.unwrap();
    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;

    // Cleanup token
    let _ = fs::remove_file(&token_path);

    if stdout_buf.is_empty() {
        let mut stderr = process.stderr.take().unwrap();
        let mut stderr_buf = String::new();
        let _ = stderr.read_to_string(&mut stderr_buf).await;
        if stderr_buf.contains("sandbox_apply: Operation not permitted") {
            println!("SKIPPING auth discovery check: Nested sandboxing blocked by environment.");
            return;
        }
    }

    assert!(
        res.is_ok() && res.unwrap().success(),
        "Process failed. Stdout: {}",
        stdout_buf
    );
    assert!(
        stdout_buf.contains("SUCCESS"),
        "Expected success message: {}",
        stdout_buf
    );

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_prevents_system_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
touch "/System/sandbox_system_violation_test" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Unauthorized /System write succeeded!"
    rm "/System/sandbox_system_violation_test" 2>/dev/null
    exit 0
else
    echo "SUCCESS: Unauthorized /System write blocked."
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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stderr = process.stderr.take().unwrap();
    let mut stdout_buf = String::new();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("SKIPPING enforcement check: Nested sandboxing blocked by environment.");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its write attempt to /System. Stdout: {}",
            stdout_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message in stdout: {}",
            stdout_buf
        );
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_prevents_secrets_access() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
# Try to read/write from ~/.ssh/nonexistent_file
# If blocked by Seatbelt, it should fail with "Permission denied".
# If not blocked, it would fail with "No such file or directory" (if it doesn't exist).
touch "$HOME/.ssh/sandbox_secrets_violation_test" 2>&1 | grep -q "Permission denied"
W_BLOCKED=$?

cat "$HOME/.ssh/sandbox_secrets_violation_test" 2>&1 | grep -q "Permission denied"
R_BLOCKED=$?

if [ $W_BLOCKED -eq 0 ] && [ $R_BLOCKED -eq 0 ]; then
    echo "SUCCESS: Secrets read/write blocked."
    exit 1
else
    echo "VIOLATION: Secrets access was not blocked!"
    exit 0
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
        std::env::remove_var("FORGE_SANDBOXED");
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(path, "S0008-B001-T05");

    let mut process = executor.start(config).await.unwrap();
    let mut stdout = process.stdout.take().unwrap();
    let mut stderr = process.stderr.take().unwrap();
    let mut stdout_buf = String::new();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stdout.read_to_string(&mut stdout_buf).await;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("SKIPPING enforcement check: Nested sandboxing blocked by environment.");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its secrets access attempt. Stdout: {}, Stderr: {}",
            stdout_buf,
            stderr_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message in stdout: {}",
            stdout_buf
        );
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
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
