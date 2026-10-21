use crate::pure::model_resolution::ModelQuotaProvider;

fn run_command_with_timeout(
    mut cmd: std::process::Command,
    timeout: std::time::Duration,
) -> Option<String> {
    use std::io::Read;
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::null());

    let mut child = crate::process_manager::ProcessManager::spawn_in_group(cmd).ok()?;
    let pgid = child.id() as i32;
    let mut stdout = child.stdout.take()?;

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });

    match rx.recv_timeout(timeout) {
        Ok(buf) => {
            let _ = child.wait();
            String::from_utf8(buf).ok()
        }
        Err(_) => {
            let _ = crate::process_manager::ProcessManager::kill_group(pgid);
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// Production implementation of ModelQuotaProvider that spawns external CLI commands.
#[derive(Debug, Clone, Copy, Default)]
pub struct CLIModelQuotaProvider;

impl ModelQuotaProvider for CLIModelQuotaProvider {
    fn fetch_usage_output(&self, bin_path: &str) -> Option<String> {
        let mut cmd = std::process::Command::new(bin_path);
        cmd.arg("--log-file")
            .arg("/dev/stderr")
            .arg("--dangerously-skip-permissions")
            .arg("--print")
            .arg("/usage");
        run_command_with_timeout(cmd, std::time::Duration::from_secs(15))
    }

    fn fetch_models_output(&self, bin_path: &str) -> Option<String> {
        let mut cmd = std::process::Command::new(bin_path);
        cmd.arg("models");
        run_command_with_timeout(cmd, std::time::Duration::from_secs(15))
    }

    fn execute_classification_prompt(&self, bin_path: &str, prompt: &str) -> Option<String> {
        let mut cmd = std::process::Command::new(bin_path);
        cmd.arg("--log-file")
            .arg("/dev/stderr")
            .arg("--disable-slash-commands")
            .arg("--effort")
            .arg("medium")
            .arg("--print")
            .arg(prompt);
        run_command_with_timeout(cmd, std::time::Duration::from_secs(90))
    }
}
