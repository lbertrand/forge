mod archival;
mod conflict;
mod dependency;
mod lifecycle;

use super::*;
use forge_core::registry::{BlueprintEntry, BlueprintStatus, SpecificationEntry, Task, TaskStatus};
use forge_core::test_utils::SERIAL_TEST;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn setup_git_repo(path: &Path) {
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
        .args(["config", "user.name", "Test"])
        .output()
        .unwrap();
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["config", "commit.gpgsign", "false"])
        .output()
        .unwrap();
}
