use super::ui::format_status;
use anyhow::Result;
use console::style;
use forge_core::registry::{self, TaskStatus};
use std::path::Path;

pub fn display_spec_detail(cwd: &Path, spec: &registry::SpecificationEntry) -> Result<()> {
    let status = spec.compute_status(cwd)?;
    println!(
        "- [{}] {}: {}",
        style(&spec.id).bold(),
        style(&spec.title).bold(),
        format_status(&status.to_string())
    );

    if let Some(blueprint_id) = &spec.blueprint {
        let blueprint_path = cwd.join(format!(
            "forge/registry/blueprints/{}/manifest.json",
            blueprint_id
        ));
        if let Ok(blueprint) = registry::read_blueprint(&blueprint_path) {
            let mut active_tasks = Vec::new();
            let mut completed_count = 0;

            for task_id in blueprint.tasks.iter() {
                let task_path = cwd.join(format!(
                    "forge/registry/blueprints/{}/tasks/{}.json",
                    blueprint_id, task_id
                ));
                if let Ok(task) = registry::read_task(&task_path) {
                    if task.status == TaskStatus::Completed || task.status == TaskStatus::Deprecated
                    {
                        completed_count += 1;
                    } else {
                        active_tasks.push(task);
                    }
                }
            }

            println!(
                "  └─ Blueprint: {} ({} completed/deprecated)",
                blueprint.title,
                style(completed_count).green()
            );

            for task in active_tasks {
                println!(
                    "     {} [Task] {}: {}",
                    style("├─").dim(),
                    task.id,
                    format_status(&task.status.to_string())
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::SpecificationEntry;
    use forge_core::sandbox::Sandbox;

    #[test]
    fn test_display_spec_detail_missing_spec_file() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            file: "nonexistent.md".to_string(),
            blueprint: None,
            status: None,
        };

        // Spec file doesn't exist - should fail at line 8
        let res = display_spec_detail(&path, &spec);
        assert!(res.is_err());
    }

    #[test]
    fn test_display_spec_detail_missing_blueprint_manifest() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            file: "S1.md".to_string(),
            blueprint: Some("B1".to_string()),
            status: None,
        };

        // No blueprint manifest - should fail at line 14
        let res = display_spec_detail(&path, &spec);
        assert!(res.is_err());
    }
}
