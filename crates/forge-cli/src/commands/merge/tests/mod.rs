mod archival;
mod conflict;
mod dependency;
mod lifecycle;

use super::*;
use forge_core::registry::pulse::{PulseContext, TaskPulse};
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

fn setup_task(root: &Path, spec_id: &str, bp_id: &str, task: &Task) {
    let reg_dir = root.join("forge/registry");
    let b_dir = reg_dir.join(format!(
        "specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&b_dir).unwrap();

    // Write task file (status will be skipped during serialization)
    let task_path = b_dir.join(format!("{}.json", task.id));
    fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

    // Write pulse state to forge/.runtime/tasks/<global_id>/pulse.json
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task.id);
    let mut context = PulseContext::default();
    context
        .extra
        .insert("status".to_string(), serde_json::to_value(task.status).unwrap());
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();
}
