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
