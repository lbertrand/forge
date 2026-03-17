use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, TaskStatus};

pub struct StatusEngine;

impl StatusEngine {
    /// Computes the overall phase of the project based on the statuses of its specifications.
    pub fn compute_project_phase(spec_statuses: &[BlueprintStatus]) -> ProjectPhase {
        // Filter out deprecated statuses for project phase computation
        let active_statuses: Vec<BlueprintStatus> = spec_statuses
            .iter()
            .copied()
            .filter(|s| *s != BlueprintStatus::Deprecated)
            .collect();

        if active_statuses.is_empty() {
            // If all specs are deprecated, the project is Idle
            return ProjectPhase::Idle;
        }

        let all_completed = active_statuses
            .iter()
            .all(|s| *s == BlueprintStatus::Verified || *s == BlueprintStatus::Implementation);
        let all_pending = active_statuses.iter().all(|s| {
            *s == BlueprintStatus::Draft
                || *s == BlueprintStatus::Proposed
                || *s == BlueprintStatus::Approved
        });

        if all_completed {
            ProjectPhase::Review
        } else if all_pending {
            ProjectPhase::Planning
        } else {
            ProjectPhase::Implementation
        }
    }

    /// Computes the status of a blueprint based on the statuses of its tasks.
    pub fn compute_blueprint_status(
        task_statuses: &[TaskStatus],
        manual_status: Option<BlueprintStatus>,
    ) -> BlueprintStatus {
        // DRAFT and PROPOSED are hard administrative locks
        if let Some(status) = manual_status
            && (status == BlueprintStatus::Draft || status == BlueprintStatus::Proposed)
        {
            return status;
        }

        let manual = manual_status.unwrap_or(BlueprintStatus::Draft);

        if task_statuses.is_empty() {
            return manual;
        }

        // Filter out deprecated tasks for completion check
        let active_tasks: Vec<TaskStatus> = task_statuses
            .iter()
            .copied()
            .filter(|s| *s != TaskStatus::Deprecated)
            .collect();

        if active_tasks.is_empty() {
            return BlueprintStatus::Deprecated;
        }

        let all_completed = active_tasks.iter().all(|s| *s == TaskStatus::Completed);
        let all_pending = active_tasks.iter().all(|s| *s == TaskStatus::Pending);

        let computed = if all_completed {
            BlueprintStatus::Verified
        } else if all_pending {
            BlueprintStatus::Approved
        } else {
            BlueprintStatus::Implementation
        };

        // Automatic promotion: Take the higher of manual vs computed
        if computed.rank() > manual.rank() {
            computed
        } else {
            manual
        }
    }

    /// Generates a Markdown task table from a slice of tasks.
    pub fn render_task_table(tasks: &[crate::registry::Task]) -> String {
        let mut table = String::from("| ID | Title | Status |\n|----|-------|--------|\n");
        for task in tasks {
            table.push_str(&format!(
                "| {} | {} | {} |\n",
                task.id, task.title, task.status
            ));
        }
        table
    }

    /// Patches the 'Status: ' line in a Markdown content string.
    pub fn patch_markdown_status(content: &str, status: &str) -> String {
        let status_line = format!("Status: {}", status);
        let lines: Vec<&str> = content.lines().collect();
        let mut new_lines: Vec<String> = Vec::new();
        let mut status_updated = false;

        for (i, line) in lines.iter().enumerate() {
            if i == 1 && line.is_empty() {
                // Skip and insert status later
            } else if line.starts_with("Status: ") {
                new_lines.push(status_line.clone());
                status_updated = true;
            } else {
                new_lines.push(line.to_string());
            }
        }

        if !status_updated {
            if !new_lines.is_empty() && new_lines[0].starts_with("# ") {
                new_lines.insert(1, "".to_string());
                new_lines.insert(2, status_line);
            } else if new_lines.is_empty() {
                new_lines.push(status_line);
            } else {
                new_lines.insert(0, status_line);
                new_lines.insert(1, "".to_string());
            }
        }

        let mut final_content = new_lines.join("\n");
        if !final_content.is_empty() {
            final_content.push('\n');
        }
        final_content
    }

    /// Patches a blueprint's content with only the dynamic task list.
    pub fn patch_blueprint_task_list(content: &str, tasks: &[crate::registry::Task]) -> String {
        let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();
        let mut new_lines: Vec<String> = Vec::new();
        let mut in_task_list = false;
        let mut task_list_updated = false;

        for line in lines {
            if line.starts_with("## 5. TASK LIST") || line.starts_with("## TASK LIST") {
                in_task_list = true;
                new_lines.push(line);
                new_lines.push("".to_string());
                let table = Self::render_task_table(tasks);
                for table_line in table.lines() {
                    new_lines.push(table_line.to_string());
                }
                task_list_updated = true;
                continue;
            }

            if in_task_list {
                if line.starts_with("##") {
                    in_task_list = false;
                    new_lines.push(line);
                }
                continue;
            }

            new_lines.push(line);
        }

        if !task_list_updated {
            new_lines.push("".to_string());
            new_lines.push("## 5. TASK LIST".to_string());
            new_lines.push("".to_string());
            let table = Self::render_task_table(tasks);
            for table_line in table.lines() {
                new_lines.push(table_line.to_string());
            }
        }

        let mut final_content = new_lines.join("\n");
        if content.ends_with('\n') && !final_content.ends_with('\n') {
            final_content.push('\n');
        }
        final_content
    }

    /// Patches a blueprint's content with both status and a dynamic task list.
    pub fn patch_blueprint_markdown(
        blueprint_id: &str,
        content: &str,
        status: &str,
        tasks: &[crate::registry::Task],
    ) -> String {
        let content = Self::patch_markdown_status(content, status);
        let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();

        // Ensure header exists
        if lines.is_empty() || !lines[0].starts_with("# ") {
            lines.insert(0, format!("# {}", blueprint_id));
            if lines.len() > 1 && !lines[1].is_empty() {
                lines.insert(1, "".to_string());
            }
        }

        let mut new_lines: Vec<String> = Vec::new();
        let mut in_task_list = false;
        let mut task_list_updated = false;

        for line in lines {
            if line.starts_with("## 5. TASK LIST") || line.starts_with("## TASK LIST") {
                in_task_list = true;
                new_lines.push(line);
                new_lines.push("".to_string());
                let table = Self::render_task_table(tasks);
                for table_line in table.lines() {
                    new_lines.push(table_line.to_string());
                }
                task_list_updated = true;
                continue;
            }

            if in_task_list {
                if line.starts_with("##") {
                    in_task_list = false;
                    new_lines.push(line);
                }
                continue;
            }

            new_lines.push(line);
        }

        if !task_list_updated {
            new_lines.push("".to_string());
            new_lines.push("## 5. TASK LIST".to_string());
            new_lines.push("".to_string());
            let table = Self::render_task_table(tasks);
            for table_line in table.lines() {
                new_lines.push(table_line.to_string());
            }
        }

        let mut final_content = new_lines.join("\n");
        if content.ends_with('\n') && !final_content.ends_with('\n') {
            final_content.push('\n');
        }
        final_content
    }
}
