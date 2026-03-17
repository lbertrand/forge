mod errors;
mod ready;
mod review;
mod spawner;
mod sync;

use super::*;
use crate::commands::work::worker::{
    TaskPulsePaths, handle_task_error, process_ready_task, process_review_task, spawn_agent,
    sync_status_from_workspace,
};
use forge_core::registry::{ErrorContext, Finding, PulseContext, Task, TaskPulse, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn setup_mock_gemini(path: &Path) -> PathBuf {
    let bin_dir = path.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let gemini_path = bin_dir.join("gemini");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Mock that handles any args and succeeds
        fs::write(
            &gemini_path,
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do shift; done\necho 'activity'\nexit 0",
        )
        .unwrap();
        let mut perms = fs::metadata(&gemini_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&gemini_path, perms).unwrap();
    }
    #[cfg(windows)]
    {
        fs::write(&gemini_path, "@echo activity\n@exit 0").unwrap();
    }
    unsafe {
        std::env::set_var("FORGE_GEMINI_BINARY", &gemini_path);
    }
    gemini_path
}

fn setup_furnace_lock(path: &Path) {
    fs::create_dir_all(path.join("forge/.runtime")).unwrap();
    fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();
}

fn setup_agent_assets(path: &Path) {
    let agent_dir = path.join("forge/assets/agents");
    fs::create_dir_all(&agent_dir).unwrap();
    let agent_md = "# AGENT: TEST\nContext: ${FORGE_TASK_ID}";
    fs::write(agent_dir.join("smith.md"), agent_md).unwrap();
    fs::write(agent_dir.join("chief.md"), agent_md).unwrap();
    fs::write(agent_dir.join("inspector.md"), agent_md).unwrap();
    fs::write(agent_dir.join("planner.md"), agent_md).unwrap();
}

fn setup_git_repo(path: &Path) {
    use std::process::Command;
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "user.name", "test"])
        .output()
        .unwrap();
    fs::write(path.join("README.md"), "init").unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("add")
        .arg(".")
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["commit", "-m", "initial commit"])
        .output()
        .unwrap();
}
