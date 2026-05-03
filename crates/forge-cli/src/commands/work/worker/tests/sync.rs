use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
use std::fs;
use tempfile::tempdir;

#[test]
fn test_read_task_aggregates_pulse_state() {
    let temp = tempdir().unwrap();
    let root = temp.path();

    let spec_id = "S0001";
    let bp_id = "B001";
    let task_id = "T01";
    let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);

    let reg_task_dir = root.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks",
        spec_id, bp_id
    ));
    fs::create_dir_all(&reg_task_dir).unwrap();
    let task_path = reg_task_dir.join(format!("{}.md", task_id));

    let task = forge_core::registry::Task {
        id: task_id.to_string(),
        blueprint: bp_id.to_string(),
        specification: spec_id.to_string(),
        title: "Test Task".to_string(),
        ears_requirements: vec!["Requirement 1".to_string()],
        ..Default::default()
    };
    fs::write(&task_path, task.to_markdown()).unwrap();

    // Pulse with status in central repo (S0012)
    let context = PulseContext {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    let pulse = TaskPulse {
        context: Some(context),
        ..Default::default()
    };
    pulse.write(root, &global_id).unwrap();

    // read_task should now show status from pulse
    let updated = forge_core::registry::read_task(&task_path).unwrap();
    assert_eq!(updated.status, TaskStatus::InProgress);
}
