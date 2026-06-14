use anyhow::Result;
use std::process::{Child, Command};

pub struct ProcessManager;

impl ProcessManager {
    /// Spawns a process in a new process group.
    ///
    /// On Unix, this uses `setpgid(0, 0)` in the child process.
    pub fn spawn_in_group(mut cmd: Command) -> Result<Child> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // setpgid(0, 0) is called in the child process before exec
            cmd.process_group(0);
        }

        Ok(cmd.spawn()?)
    }

    /// Kills all processes in the specified process group.
    ///
    /// This uses the Unix `kill` system call with a negative PID to target the entire group.
    #[cfg(unix)]
    pub fn kill_group(pgid: i32) -> Result<()> {
        if pgid <= 0 {
            return Err(anyhow::anyhow!("Invalid process group ID: {}", pgid));
        }
        // Negative PID targets the entire process group
        let res = unsafe { libc::kill(-pgid, libc::SIGTERM) };
        if res == 0 {
            Ok(())
        } else {
            let err = std::io::Error::last_os_error();
            // ESRCH (NotFound) means the process group doesn't exist, which we treat as success
            if err.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(anyhow::anyhow!(
                    "Failed to kill process group {}: {}",
                    pgid,
                    err
                ))
            }
        }
    }

    /// Non-Unix implementation of kill_group (placeholder).
    #[cfg(not(unix))]
    pub fn kill_group(_pgid: i32) -> Result<()> {
        anyhow::bail!("Process group killing is only supported on Unix systems")
    }
}

#[cfg(test)]
mod tests;
