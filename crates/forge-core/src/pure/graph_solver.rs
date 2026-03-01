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
        let all_pending = active_statuses
            .iter()
            .all(|s| *s == BlueprintStatus::Draft || *s == BlueprintStatus::Proposed);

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
}
