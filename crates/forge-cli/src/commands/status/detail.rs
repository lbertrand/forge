use super::ui::format_status;
use anyhow::Result;
use console::style;
use forge_core::pure::task_machine::BlueprintStatus;
use forge_core::registry::{self, TaskStatus};
use std::path::Path;

pub fn display_spec_detail(_cwd: &Path, spec: &registry::SpecificationEntry) -> Result<()> {
    let status = spec.compute_status();
    println!(
        "  {} [{}] {}: {}",
        style("→").yellow(),
        style(&spec.id).bold(),
        style(&spec.title).bold(),
        format_status(&status.to_string())
    );

    let blueprints_count = spec.blueprints.len();
    for (bp_idx, bp_entry) in spec.blueprints.iter().enumerate() {
        let bp_status = bp_entry.compute_status();
        let is_last_bp = bp_idx == blueprints_count - 1;
        let bp_connector = if is_last_bp { "└─" } else { "├─" };
        let task_indent = if is_last_bp { "  " } else { "│ " };

        let mut active_tasks = Vec::new();
        let mut completed_count = 0;

        for task in &bp_entry.tasks {
            if task.status == TaskStatus::Completed || task.status == TaskStatus::Deprecated {
                completed_count += 1;
            } else {
                active_tasks.push(task);
            }
        }

        if bp_status == BlueprintStatus::Implementation {
            // Detailed Implementation view
            println!(
                "     {} Blueprint: {} ({} completed/deprecated)",
                style(bp_connector).dim(),
                style(&bp_entry.title).bold(),
                style(completed_count).green()
            );

            let active_tasks_count = active_tasks.len();
            for (task_idx, task) in active_tasks.iter().enumerate() {
                let is_last_task = task_idx == active_tasks_count - 1;
                let task_connector = if is_last_task { "└─" } else { "├─" };

                println!(
                    "     {}  {} [Task] {}: {}",
                    style(task_indent).dim(),
                    style(task_connector).dim(),
                    task.id,
                    format_status(&task.status.to_string())
                );
            }
        } else {
            // Collapsed summary for other states
            let summary = if bp_status == BlueprintStatus::Verified {
                format!("{} tasks total", bp_entry.tasks.len())
            } else {
                format!(
                    "{} completed, {} active/pending",
                    completed_count,
                    active_tasks.len()
                )
            };

            println!(
                "     {} Blueprint: {} ({}): {}",
                style(bp_connector).dim(),
                style(&bp_entry.title).bold(),
                format_status(&bp_status.to_string()),
                style(summary).dim()
            );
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
    fn test_display_spec_detail_smoke() {
        let sandbox = Sandbox::new();
        let path = sandbox.path();

        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "S1".to_string(),
            status: None,
            blueprints: vec![],
        };

        let res = display_spec_detail(&path, &spec);
        assert!(res.is_ok());
    }
}
