use super::*;
use std::process::Command;
use std::thread;
use std::time::Duration;

#[cfg(unix)]
mod when_killing_a_process_group_recursively {
    use super::*;

    #[test]
    fn should_terminate_both_parent_and_child_processes() -> Result<()> {
        // Create a script that spawns a background child and then sleeps
        let temp_dir = tempfile::tempdir()?;
        let script_path = temp_dir.path().join("parent.sh");
        let child_log = temp_dir.path().join("child.log");

        std::fs::write(
            &script_path,
            format!("#!/bin/sh\n(sleep 10 > {:?}) & \nsleep 10\n", child_log),
        )?;

        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&script_path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms)?;

        // Start the parent process
        let mut child = ProcessManager::spawn_in_group(Command::new(&script_path))?;

        let pid = child.id() as i32;

        // Find the child PID (sleep 10) with retries to handle startup delay under coverage/instrumentation
        let mut child_pid_str = String::new();
        let start_time = std::time::Instant::now();
        while start_time.elapsed() < Duration::from_secs(5) {
            let pgrep_output = Command::new("pgrep")
                .arg("-P")
                .arg(pid.to_string())
                .output()?;
            let stdout = String::from_utf8_lossy(&pgrep_output.stdout);
            let trimmed = stdout.trim().lines().next().unwrap_or("").to_string();
            if !trimmed.is_empty() {
                child_pid_str = trimmed;
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }

        let child_pid: i32 = child_pid_str
            .parse()
            .map_err(|e| anyhow::anyhow!("Failed to parse PID '{}': {}", child_pid_str, e))?;

        // Verify parent and child are running
        assert!(child.try_wait()?.is_none());
        assert_eq!(unsafe { libc::kill(child_pid, 0) }, 0);

        // Call kill_group.
        ProcessManager::kill_group(pid)?;

        // Wait for parent to exit
        let _ = child.wait();

        // Verify parent and child are dead
        assert!(child.try_wait()?.is_some());

        // Check if child_pid is dead
        // kill(pid, 0) returns -1 and sets errno to ESRCH if process doesn't exist
        thread::sleep(Duration::from_millis(200)); // Give it a moment to die
        let res = unsafe { libc::kill(child_pid, 0) };
        assert_ne!(res, 0, "Child process {} should be dead", child_pid);

        Ok(())
    }

    #[test]
    fn should_return_error_for_invalid_pgid() {
        assert!(ProcessManager::kill_group(0).is_err());
        assert!(ProcessManager::kill_group(-1).is_err());
    }
}
