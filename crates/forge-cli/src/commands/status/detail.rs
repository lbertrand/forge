use super::ui::{format_status, render_progress_bar, style_for_status};
use anyhow::Result;
use console::style;
use forge_core::pure::task_machine::{BlueprintStatus, PulsePhase};
use forge_core::registry::{self, TaskStatus};
use std::path::Path;

pub fn display_spec_detail(cwd: &Path, spec: &registry::SpecificationEntry) -> Result<()> {
    display_spec_detail_with_writer(cwd, spec, &mut std::io::stdout())
}

pub fn display_spec_detail_with_writer<W: std::io::Write>(
    _cwd: &Path,
    spec: &registry::SpecificationEntry,
    writer: &mut W,
) -> Result<()> {
    let status = spec.compute_status();

    // Calculate aggregate spec progress
    let mut total_tasks = 0;
    let mut total_completed = 0;
    for bp in &spec.blueprints {
        total_tasks += bp.tasks.len();
        total_completed += bp
            .tasks
            .iter()
            .filter(|t| {
                t.computed_status == TaskStatus::Completed
                    || t.computed_status == TaskStatus::Deprecated
            })
            .count();
    }

    writeln!(
        writer,
        "  {} [{}] {} {}",
        style("→").yellow(),
        style_for_status(&status.to_string())
            .apply_to(&spec.id)
            .bold(),
        style(&spec.title).white().bold(),
        style(render_progress_bar(total_completed, total_tasks)).green()
    )?;

    let blueprints_count = spec.blueprints.len();
    for (bp_idx, bp_entry) in spec.blueprints.iter().enumerate() {
        let bp_status = bp_entry.compute_status();
        let is_last_bp = bp_idx == blueprints_count - 1;
        let bp_connector = if is_last_bp { "└─" } else { "├─" };
        let task_indent = if is_last_bp { "  " } else { "│ " };

        let mut active_tasks = Vec::new();
        let mut completed_count = 0;

        for task in &bp_entry.tasks {
            if task.computed_status == TaskStatus::Completed
                || task.computed_status == TaskStatus::Deprecated
            {
                completed_count += 1;
            } else {
                active_tasks.push(task);
            }
        }

        if bp_status == BlueprintStatus::Implementation {
            // Detailed Implementation view
            writeln!(
                writer,
                "     {} [{}] {} {}",
                style(bp_connector).dim(),
                style_for_status(&bp_status.to_string())
                    .apply_to(&bp_entry.id)
                    .bold(),
                style(&bp_entry.title).white().bold(),
                style(render_progress_bar(completed_count, bp_entry.tasks.len())).green()
            )?;

            let active_tasks_count = active_tasks.len();
            for (task_idx, task) in active_tasks.iter().enumerate() {
                let is_last_task = task_idx == active_tasks_count - 1;
                let task_connector = if is_last_task { "└─" } else { "├─" };

                let phase_suffix = if task.computed_phase != PulsePhase::Idle {
                    format!(" ({})", task.computed_phase)
                } else {
                    "".to_string()
                };

                writeln!(
                    writer,
                    "     {}  {} [{}] {}: {}{}",
                    style(task_indent).dim(),
                    style(task_connector).dim(),
                    style_for_status(&task.computed_status.to_string()).apply_to(&task.id),
                    style(&task.title).white().bold(),
                    format_status(&task.computed_status.to_string()),
                    style(phase_suffix).dim()
                )?;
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

            writeln!(
                writer,
                "     {} [{}] {} {} {}",
                style(bp_connector).dim(),
                style_for_status(&bp_status.to_string())
                    .apply_to(&bp_entry.id)
                    .bold(),
                style(&bp_entry.title).white().bold(),
                style(render_progress_bar(completed_count, bp_entry.tasks.len())).green(),
                style(summary).white()
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::registry::SpecificationEntry;
    use forge_core::registry::manifest::TaskEntry;
    use forge_core::sandbox::Sandbox;

    mod when_displaying_specification_details {
        use super::*;

        #[test]
        fn should_exhaustively_render_all_blueprints_and_tasks() {
            let sandbox = Sandbox::new();
            let path = sandbox.path();

            let spec = SpecificationEntry {
                id: "S1".to_string(),
                title: "S1".to_string(),
                blueprints: vec![
                    registry::BlueprintEntry {
                        id: "B1".to_string(),
                        title: "B1".to_string(),
                        tasks: vec![
                            TaskEntry {
                                id: "T1".to_string(),
                                title: "T1".to_string(),
                                status: TaskStatus::InProgress,
                                computed_status: TaskStatus::InProgress,
                                computed_phase: PulsePhase::Implementation,
                                ..Default::default()
                            },
                            TaskEntry {
                                id: "T2".to_string(),
                                title: "T2".to_string(),
                                status: TaskStatus::Completed,
                                computed_status: TaskStatus::Completed,
                                computed_phase: PulsePhase::Idle,
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                    registry::BlueprintEntry {
                        id: "B2".to_string(),
                        title: "B2".to_string(),
                        tasks: vec![TaskEntry {
                            id: "T3".to_string(),
                            title: "T3".to_string(),
                            status: TaskStatus::Completed,
                            computed_status: TaskStatus::Completed,
                            computed_phase: PulsePhase::Idle,
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    registry::BlueprintEntry {
                        id: "B3".to_string(),
                        title: "B3".to_string(),
                        tasks: vec![],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            };

            let mut writer = Vec::new();
            let res = display_spec_detail_with_writer(&path, &spec, &mut writer);
            assert!(res.is_ok());
        }
    }
}
