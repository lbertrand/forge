use forge_core::registry::{PulseContext, TaskPulse, TaskStatus};
use std::fs;
use tempfile::tempdir;

mod when_reading_task_with_existing_pulse {
    use super::*;

    #[test]
    fn should_aggregate_pulse_state() {
        let temp_dir = tempdir().unwrap();
        let root_path = temp_dir.path();

        let specification_id = "S0001";
        let blueprint_id = "B001";
        let task_id = "T01";
        let global_id = format!("{}-{}-{}", specification_id, blueprint_id, task_id);

        let registry_task_dir = root_path.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks",
            specification_id, blueprint_id
        ));
        fs::create_dir_all(&registry_task_dir).unwrap();
        let task_path = registry_task_dir.join(format!("{}.md", task_id));

        let task = forge_core::registry::Task {
            id: task_id.to_string(),
            blueprint: blueprint_id.to_string(),
            specification: specification_id.to_string(),
            title: "Test Task".to_string(),
            ears_requirements: vec!["Requirement 1".to_string()],
            ..Default::default()
        };
        fs::write(&task_path, task.to_markdown()).unwrap();

        // Pulse with status in central repo
        let context = PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        };
        let pulse = TaskPulse {
            context: Some(context),
            ..Default::default()
        };
        pulse.write(root_path, &global_id).unwrap();

        // read_task should now show status from pulse
        let updated_task = forge_core::registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::InProgress);
    }
}
