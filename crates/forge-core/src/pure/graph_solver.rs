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
            // If all tasks were deprecated, the blueprint itself is effectively deprecated
            // unless it was already marked as something else.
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
                // Split table into lines and push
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

pub struct DependencyResolver;

impl DependencyResolver {
    /// Identifies tasks that should be promoted from PENDING to READY.
    /// Returns a list of task IDs that satisfy all their dependencies.
    pub fn identify_promotable_tasks(
        all_tasks: &std::collections::HashMap<String, crate::registry::Task>,
    ) -> Vec<String> {
        let mut promotable = Vec::new();

        for (id, task) in all_tasks {
            if task.status == TaskStatus::Pending {
                let mut all_deps_satisfied = true;
                for dep_id in &task.depends_on {
                    if let Some(dep_task) = all_tasks.get(dep_id) {
                        if dep_task.status != TaskStatus::Completed
                            && dep_task.status != TaskStatus::Deprecated
                        {
                            all_deps_satisfied = false;
                            break;
                        }
                    } else {
                        // Dependency missing? Treat as unsatisfied
                        all_deps_satisfied = false;
                        break;
                    }
                }

                if all_deps_satisfied {
                    promotable.push(id.clone());
                }
            }
        }

        promotable.sort();
        promotable
    }

    /// Sorts tasks for execution based on priority: REVIEW tasks first, then others (READY/IN_PROGRESS).
    /// Within the same priority, tasks are sorted by ID for determinism.
    pub fn sort_tasks_for_execution(
        tasks: Vec<crate::registry::Task>,
    ) -> (Vec<crate::registry::Task>, Vec<crate::registry::Task>) {
        let mut review_tasks = Vec::new();
        let mut ready_tasks = Vec::new();

        for task in tasks {
            if task.status == TaskStatus::Review {
                review_tasks.push(task);
            } else if task.status == TaskStatus::Ready || task.status == TaskStatus::InProgress {
                ready_tasks.push(task);
            }
        }

        review_tasks.sort_by(|a, b| a.id.cmp(&b.id));
        ready_tasks.sort_by(|a, b| a.id.cmp(&b.id));

        (review_tasks, ready_tasks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_project_phase() {
        assert_eq!(StatusEngine::compute_project_phase(&[]), ProjectPhase::Idle);
        assert_eq!(
            StatusEngine::compute_project_phase(&[
                BlueprintStatus::Verified,
                BlueprintStatus::Implementation
            ]),
            ProjectPhase::Review
        );
        assert_eq!(
            StatusEngine::compute_project_phase(&[
                BlueprintStatus::Draft,
                BlueprintStatus::Deprecated
            ]),
            ProjectPhase::Planning
        );
        assert_eq!(
            StatusEngine::compute_project_phase(&[
                BlueprintStatus::Implementation,
                BlueprintStatus::Draft
            ]),
            ProjectPhase::Implementation
        );
    }

    #[test]
    fn test_compute_blueprint_status() {
        // Empty tasks fallback to manual
        assert_eq!(
            StatusEngine::compute_blueprint_status(&[], Some(BlueprintStatus::Approved)),
            BlueprintStatus::Approved
        );

        // All completed -> Verified
        assert_eq!(
            StatusEngine::compute_blueprint_status(
                &[TaskStatus::Completed, TaskStatus::Deprecated],
                None
            ),
            BlueprintStatus::Verified
        );

        // Mix -> Implementation
        assert_eq!(
            StatusEngine::compute_blueprint_status(
                &[TaskStatus::Completed, TaskStatus::InProgress],
                None
            ),
            BlueprintStatus::Implementation
        );

        // All deprecated -> Deprecated
        assert_eq!(
            StatusEngine::compute_blueprint_status(&[TaskStatus::Deprecated], None),
            BlueprintStatus::Deprecated
        );
    }

    #[test]
    fn test_identify_promotable_tasks() {
        let mut tasks = std::collections::HashMap::new();
        tasks.insert(
            "T1".to_string(),
            crate::registry::Task {
                id: "T1".to_string(),
                status: TaskStatus::Completed,
                ..Default::default()
            },
        );
        tasks.insert(
            "T2".to_string(),
            crate::registry::Task {
                id: "T2".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T1".to_string()],
                ..Default::default()
            },
        );
        tasks.insert(
            "T3".to_string(),
            crate::registry::Task {
                id: "T3".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["T2".to_string()],
                ..Default::default()
            },
        );
        tasks.insert(
            "T4".to_string(),
            crate::registry::Task {
                id: "T4".to_string(),
                status: TaskStatus::Pending,
                depends_on: vec!["MISSING".to_string()],
                ..Default::default()
            },
        );

        let promotable = DependencyResolver::identify_promotable_tasks(&tasks);
        assert_eq!(promotable, vec!["T2"]);
    }

    #[test]
    fn test_sort_tasks_for_execution() {
        let tasks = vec![
            crate::registry::Task {
                id: "T2".to_string(),
                status: TaskStatus::Ready,
                ..Default::default()
            },
            crate::registry::Task {
                id: "T1".to_string(),
                status: TaskStatus::Review,
                ..Default::default()
            },
            crate::registry::Task {
                id: "T3".to_string(),
                status: TaskStatus::InProgress,
                ..Default::default()
            },
            crate::registry::Task {
                id: "T0".to_string(),
                status: TaskStatus::Review,
                ..Default::default()
            },
        ];

        let (review, ready) = DependencyResolver::sort_tasks_for_execution(tasks);
        assert_eq!(review[0].id, "T0");
        assert_eq!(review[1].id, "T1");
        assert_eq!(ready[0].id, "T2");
        assert_eq!(ready[1].id, "T3");
    }

    #[test]
    fn test_sort_tasks_empty() {
        let (review, ready) = DependencyResolver::sort_tasks_for_execution(vec![]);
        assert!(review.is_empty());
        assert!(ready.is_empty());
    }

    #[test]
    fn test_patch_markdown_status() {
        let content = "# Title\n\nSome text.";
        let patched = StatusEngine::patch_markdown_status(content, "READY");
        assert!(patched.contains("Status: READY"));
        assert!(patched.starts_with("# Title\n\nStatus: READY"));

        let existing = "# Title\nStatus: DRAFT\n\nSome text.";
        let patched2 = StatusEngine::patch_markdown_status(existing, "READY");
        assert!(patched2.contains("Status: READY"));
        assert!(!patched2.contains("Status: DRAFT"));

        let empty = "";
        let patched3 = StatusEngine::patch_markdown_status(empty, "READY");
        assert_eq!(patched3, "Status: READY\n");

        let no_title = "Just text.";
        let patched4 = StatusEngine::patch_markdown_status(no_title, "READY");
        assert!(patched4.starts_with("Status: READY\n\nJust text."));
    }

    #[test]
    fn test_patch_blueprint_markdown() {
        let content = "# Blueprint\n\n## 5. TASK LIST\n\n| Existing | Table |\n";
        let task = crate::registry::Task {
            id: "T1".to_string(),
            title: "T1".to_string(),
            status: TaskStatus::Ready,
            ..Default::default()
        };
        let patched = StatusEngine::patch_blueprint_markdown("B1", content, "READY", &[task]);
        assert!(patched.contains("Status: READY"));
        assert!(patched.contains("| T1 | T1 | READY |"));
        assert!(!patched.contains("| Existing | Table |"));

        let no_list = "# Blueprint\n\nSome text.";
        let task2 = crate::registry::Task {
            id: "T2".to_string(),
            title: "T2".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        let patched2 = StatusEngine::patch_blueprint_markdown("B1", no_list, "COMPLETED", &[task2]);
        assert!(patched2.contains("## 5. TASK LIST"));
        assert!(patched2.contains("| T2 | T2 | COMPLETED |"));
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn test_project_phase_invariants(statuses in prop::collection::vec(any::<BlueprintStatus>(), 0..20)) {
            let phase = StatusEngine::compute_project_phase(&statuses);
            let any_draft_or_proposed = statuses.iter().any(|s| *s == BlueprintStatus::Draft || *s == BlueprintStatus::Proposed);
            let any_active = statuses.iter().any(|s| *s == BlueprintStatus::Implementation || *s == BlueprintStatus::Verified);
            if any_draft_or_proposed && !any_active {
                assert_eq!(phase, ProjectPhase::Planning);
            }
            if !statuses.is_empty() && statuses.iter().all(|s| *s == BlueprintStatus::Verified || *s == BlueprintStatus::Implementation || *s == BlueprintStatus::Deprecated)
               && statuses.iter().any(|s| *s != BlueprintStatus::Deprecated) {
                assert_eq!(phase, ProjectPhase::Review);
            }
        }

        #[test]
        fn test_blueprint_status_invariants(statuses in prop::collection::vec(any::<TaskStatus>(), 0..20)) {
            let blueprint_status = StatusEngine::compute_blueprint_status(&statuses, None);
            let any_incomplete = statuses.iter().any(|s| *s != TaskStatus::Completed && *s != TaskStatus::Deprecated);
            if any_incomplete {
                assert_ne!(blueprint_status, BlueprintStatus::Verified);
            }
            if !statuses.is_empty() && statuses.iter().all(|s| *s == TaskStatus::Deprecated) {
                assert_eq!(blueprint_status, BlueprintStatus::Deprecated);
            }
        }

        #[test]
        fn test_identify_promotable_tasks_invariants(tasks in prop::collection::hash_map(".*", any::<crate::registry::Task>(), 0..10)) {
            let promotable = DependencyResolver::identify_promotable_tasks(&tasks);
            for id in promotable {
                let task = tasks.get(&id).unwrap();
                assert_eq!(task.status, TaskStatus::Pending);
                for dep_id in &task.depends_on {
                    let dep = tasks.get(dep_id).unwrap();
                    assert!(dep.status == TaskStatus::Completed || dep.status == TaskStatus::Deprecated);
                }
            }
        }
    }
}
