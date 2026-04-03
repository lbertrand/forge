use super::ui::format_status;
use anyhow::Result;
use console::style;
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

    for bp_entry in &spec.blueprints {
        let mut active_tasks = Vec::new();
        let mut completed_count = 0;

        for task in &bp_entry.tasks {
            if task.status == TaskStatus::Completed 
                || task.status == TaskStatus::Deprecated 
            {
                completed_count += 1;
            } else {
                active_tasks.push(task);
            }
        }


        println!(
            "     └─ Blueprint: {} ({} completed/deprecated)",
            bp_entry.title,
            style(completed_count).green()
        );

        for task in active_tasks {
            println!(
                "        {} [Task] {}: {}",
                style("├─").dim(),
                task.id,
                format_status(&task.status.to_string())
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
            blueprints: vec![],
        };

        let res = display_spec_detail(&path, &spec);
        assert!(res.is_ok());
    }
}
