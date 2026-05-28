mod archival;
mod conflict;
mod dependency;
mod lifecycle;
mod semantic_conflict;

use super::*;
use forge_core::registry::manifest::TaskEntry;
use forge_core::registry::pulse::{PulseContext, TaskPulse};
use forge_core::registry::{BlueprintEntry, SpecificationEntry, Task, TaskStatus};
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

fn setup_task(root: &Path, spec_id: &str, bp_id: &str, task: &Task) {
    let mut task = task.clone();
    task.specification = spec_id.to_string();
    task.blueprint = bp_id.to_string();

    let reg_dir = root.join("forge/registry");
    let b_dir = reg_dir.join(format!(
        "specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();

    // Write task file (Markdown Only - S0012-B001-T09)
    let task_path = b_dir.join(format!("{}.md", task.id));
    fs::write(&task_path, task.to_markdown()).unwrap();

    // Write pulse state to forge/_runtime/tasks/<global_id>/pulse.json
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task.id);
    let context = PulseContext {
        status: Some(task.status),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();
}
