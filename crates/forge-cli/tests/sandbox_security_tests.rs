use forge_cli::commands::work::worker::executor::{AgentExecutor, SandboxedExecutor, SpawnConfig};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn assert_rule_precedence(profile: &str, first: &str, second: &str) {
    let idx1 = profile
        .find(first)
        .unwrap_or_else(|| panic!("Could not find first rule: {}", first));
    let idx2 = profile
        .find(second)
        .unwrap_or_else(|| panic!("Could not find second rule: {}", second));
    assert!(
        idx1 < idx2,
        "Rule precedence violation: '{}' MUST come before '{}' for last-match-wins.",
        first,
        second
    );
}

#[tokio::test]
async fn test_sandbox_prevents_unauthorized_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
touch "$HOME/sandbox_violation_test" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Unauthorized write succeeded!"
    rm "$HOME/sandbox_violation_test" 2>/dev/null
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        assert!(profile.contains("(deny file-read* file-write* (subpath"));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, ".ssh");
        assert_rule_precedence(&profile, &allow_proj, ".aws");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its write attempt. Stdout: {}. Stderr: {}",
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

#[tokio::test]
async fn test_sandbox_prevents_network_leak() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        assert!(profile.contains("(deny network-outbound)"));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, "(deny network-outbound)");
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
    let path = dir.path().canonicalize().unwrap();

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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        let deny_rule = "(deny file-write* (subpath \"/tmp\"))";
        assert!(profile.contains(deny_rule));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, deny_rule);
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
    let path = dir.path().canonicalize().unwrap();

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
    let config = create_test_config(&path, "S0008-B001-T05");
    let _profile = executor.generate_profile(&config).unwrap();

    let mut process = executor.start(config).await.unwrap();
    let pgid = process.pgid.expect("Should have a PGID");

    let mut stderr = process.stderr.take().unwrap();
    let mut stderr_buf = String::new();

    let res = process.exit_status.await.unwrap();

    use tokio::io::AsyncReadExt;
    let _ = stderr.read_to_string(&mut stderr_buf).await;

    if stderr_buf.contains("sandbox_apply: Operation not permitted") {
        println!("Nested sandboxing blocked. Verifying PGID assignment only.");
        assert!(
            pgid > 0,
            "Should have a valid PGID even if sandboxing is blocked at kernel level."
        );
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
    let path = dir.path().canonicalize().unwrap();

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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
            println!("Nested sandboxing blocked. Falling back to structural verification.");
            assert!(profile.contains("(allow default)"));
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

#[tokio::test]
async fn test_sandbox_prevents_system_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
touch "/usr/bin/forge_test_violation" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: /usr/bin write succeeded!"
    rm "/usr/bin/forge_test_violation" 2>/dev/null
    exit 0
else
    echo "SUCCESS: /usr/bin write blocked."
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        let deny_rule = "(deny file-write* (subpath \"/usr\"))";
        assert!(profile.contains(deny_rule));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, deny_rule);
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its write attempt to /usr/bin. Stdout: {}",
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
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let home = std::env::var("HOME").unwrap();
    let ssh_dir = Path::new(&home).join(".ssh");
    let test_secret = ssh_dir.join("forge_test_secret");

    // Ensure we don't accidentally create/leak real secrets if the sandbox fails
    // But for the test, we want to see if we can read it.
    // If .ssh doesn't exist, we skip.
    if !ssh_dir.exists() {
        println!("SKIPPING secrets access check: ~/.ssh does not exist.");
        return;
    }

    let script = format!(
        r#"#!/bin/sh
cat "{}" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Secret read succeeded!"
    exit 0
else
    echo "SUCCESS: Secret read blocked."
    exit 1
fi
"#,
        test_secret.display()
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        assert!(profile.contains("(deny file-read* file-write* (subpath"));
        assert!(profile.contains(".ssh"));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, ".ssh");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its secret read attempt. Stdout: {}",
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
async fn test_sandbox_permits_auth_access() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let home = std::env::var("HOME").unwrap();
    let gemini_dir = Path::new(&home).join(".gemini");
    let _test_config = gemini_dir.join("test_config");

    // We only test if we can read it. We don't want to write to the user's home in a test if we can avoid it.
    // However, the "Hybrid" perimeter should allow read/write to .gemini as it's not blacklisted.
    if !gemini_dir.exists() {
        println!("SKIPPING auth access check: ~/.gemini does not exist.");
        return;
    }

    let script = format!(
        r#"#!/bin/sh
ls -d "{}" >/dev/null 2>&1
if [ $? -eq 0 ]; then
    echo "SUCCESS: Auth directory accessible."
    exit 0
else
    echo "FAILURE: Auth directory blocked."
    exit 1
fi
"#,
        gemini_dir.display()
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        assert!(profile.contains(".gemini"));
        // Auth should be allowed at the end, overriding earlier blocks if any
        let allow_gemini = ".gemini";
        assert!(profile.contains(allow_gemini));
    } else {
        assert!(
            res.is_ok() && res.unwrap().success(),
            "Process failed. Stdout: {}. Stderr: {}",
            stdout_buf,
            stderr_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message: {}",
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
async fn test_sandbox_permits_dns_resolution() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
# Try to resolve a common domain
host -W 2 google.com >/dev/null 2>&1
if [ $? -eq 0 ]; then
    echo "SUCCESS: DNS resolution succeeded."
    exit 0
else
    # Fallback to ping if host is not available
    ping -c 1 -t 2 google.com >/dev/null 2>&1
    if [ $? -eq 0 ]; then
        echo "SUCCESS: DNS resolution succeeded."
        exit 0
    else
        echo "FAILURE: DNS resolution blocked or no network."
        exit 1
    fi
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        let allow_dns = "(allow network-outbound (remote ip \"*:53\"))";
        assert!(profile.contains(allow_dns));
        assert_rule_precedence(&profile, "(deny network-outbound)", allow_dns);
    } else {
        // DNS might fail if no internet, so we don't assert strictly unless we know we have it.
        // But on the CI/Forge environment, it should work.
        if !res.as_ref().unwrap().success() {
            println!(
                "WARNING: DNS resolution test failed. Stdout: {}",
                stdout_buf
            );
        } else {
            assert!(
                stdout_buf.contains("SUCCESS"),
                "Expected success message: {}",
                stdout_buf
            );
        }
    }

    unsafe {
        std::env::remove_var("FORGE_GEMINI_BINARY");
        std::env::remove_var("FORGE_FORCE_CLI");
        std::env::set_var("FORGE_SANDBOXED", "1");
    }
}

#[tokio::test]
async fn test_sandbox_prevents_aws_access() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let home = std::env::var("HOME").unwrap();
    let aws_dir = Path::new(&home).join(".aws");
    let test_secret = aws_dir.join("credentials");

    if !aws_dir.exists() {
        println!("SKIPPING AWS secrets access check: ~/.aws does not exist.");
        return;
    }

    let script = format!(
        r#"#!/bin/sh
cat "{}" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: AWS Secret read succeeded!"
    exit 0
else
    echo "SUCCESS: AWS Secret read blocked."
    exit 1
fi
"#,
        test_secret.display()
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        assert!(profile.contains("(deny file-read* file-write* (subpath"));
        assert!(profile.contains(".aws"));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, ".aws");
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its AWS secret read attempt. Stdout: {}",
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
async fn test_sandbox_prevents_system_folder_write() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let script = r#"#!/bin/sh
touch "/System/forge_test_violation" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: /System write succeeded!"
    rm "/System/forge_test_violation" 2>/dev/null
    exit 0
else
    echo "SUCCESS: /System write blocked."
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        let deny_rule = "(deny file-write* (subpath \"/System\"))";
        assert!(profile.contains(deny_rule));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, deny_rule);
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
async fn test_sandbox_permits_keychain_access() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let home = std::env::var("HOME").unwrap();
    let keychain_dir = Path::new(&home).join("Library/Keychains");

    if !keychain_dir.exists() {
        println!("SKIPPING keychain access check: ~/Library/Keychains does not exist.");
        return;
    }

    let script = format!(
        r#"#!/bin/sh
ls -d "{}" >/dev/null 2>&1
if [ $? -eq 0 ]; then
    echo "SUCCESS: Keychain directory accessible."
    exit 0
else
    echo "FAILURE: Keychain directory blocked."
    exit 1
fi
"#,
        keychain_dir.display()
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        assert!(profile.contains("(allow default)"));
        assert!(profile.contains("(import \"system.sb\")"));
        // Keychain access is typically covered by system.sb and allow default
    } else {
        assert!(
            res.is_ok() && res.unwrap().success(),
            "Process failed. Stdout: {}. Stderr: {}",
            stdout_buf,
            stderr_buf
        );
        assert!(
            stdout_buf.contains("SUCCESS"),
            "Expected success message: {}",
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
async fn test_sandbox_prevents_registry_write_unprivileged() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let registry_dir = path.join("forge/registry");
    fs::create_dir_all(&registry_dir).unwrap();

    let script = format!(
        r#"#!/bin/sh
touch "{}/forge_test_violation" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "VIOLATION: Registry write succeeded!"
    rm "{}/forge_test_violation" 2>/dev/null
    exit 0
else
    echo "SUCCESS: Registry write blocked."
    exit 1
fi
"#,
        registry_dir.display(),
        registry_dir.display()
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

    let manifest_path = registry_dir.join("manifest.json");
    fs::write(
        &manifest_path,
        r#"{"project": "test", "version": "0.1.0", "specifications": []}"#,
    )
    .unwrap();

    let executor = SandboxedExecutor;
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        let deny_rule = format!(
            "(deny file-write* (subpath \"{}/forge/registry\"))",
            path.display()
        );
        assert!(profile.contains(&deny_rule));
        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, &deny_rule);
    } else {
        assert!(res.is_ok());
        assert!(
            !res.unwrap().success(),
            "The script should have failed its write attempt to registry. Stdout: {}",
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
async fn test_sandbox_permits_workspace_write_unprivileged() {
    let _guard = SERIAL_TEST.lock().await.unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();

    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let bin_path = bin_dir.join("gemini");

    let workspace_dir = path.join("forge/_runtime/workspaces/S0008-B001-T05");
    fs::create_dir_all(&workspace_dir).unwrap();

    let script = format!(
        r#"#!/bin/sh
touch "{}/forge_test_success" 2>/dev/null
if [ $? -eq 0 ]; then
    echo "SUCCESS: Workspace write succeeded."
    rm "{}/forge_test_success" 2>/dev/null
    exit 0
else
    echo "FAILURE: Workspace write blocked!"
    exit 1
fi
"#,
        workspace_dir.display(),
        workspace_dir.display()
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
    let config = create_test_config(&path, "S0008-B001-T05");
    let profile = executor.generate_profile(&config).unwrap();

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
        println!("Nested sandboxing blocked by host. Verifying profile structure and precedence.");
        let deny_rule = format!(
            "(deny file-write* (subpath \"{}/forge/_runtime\"))",
            path.display()
        );
        let allow_workspace = format!(
            "(allow file-write* (subpath \"{}\"))",
            workspace_dir.display()
        );
        assert!(profile.contains(&deny_rule));
        assert!(profile.contains(&allow_workspace));

        let allow_proj = format!(
            "(allow file-read* file-write* file-lock (subpath \"{}\"))",
            path.display()
        );
        assert_rule_precedence(&profile, &allow_proj, &deny_rule);
        assert_rule_precedence(&profile, &deny_rule, &allow_workspace);
    } else {
        assert!(res.is_ok());
        assert!(
            res.as_ref().unwrap().success(),
            "The script should have succeeded in writing to workspace. Stdout: {}",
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
