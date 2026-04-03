use crate::pure::task_machine::{BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus};

pub struct StatusEngine;

impl StatusEngine {
    /// Computes the overall phase of the project based on the statuses of its specifications.
    pub fn compute_project_phase(spec_statuses: &[SpecificationStatus]) -> ProjectPhase {
        if spec_statuses.is_empty() {
            return ProjectPhase::Idle;
        }

        // If all are verified or deprecated, we are in stabilization
        if spec_statuses
            .iter()
            .all(|s| *s == SpecificationStatus::Verified || *s == SpecificationStatus::Deprecated)
        {
            return ProjectPhase::Stabilization;
        }

        // If any are implementation, we are in implementation
        if spec_statuses
            .iter()
            .any(|s| *s == SpecificationStatus::Implementation)
        {
            return ProjectPhase::Implementation;
        }

        // Default to Planning if we have approved/proposed work but no implementation yet
        ProjectPhase::Planning
    }

    /// Computes the status of a blueprint based on its constituent tasks.
    pub fn compute_blueprint_status(
        task_statuses: &[TaskStatus],
        current_status: Option<BlueprintStatus>,
    ) -> BlueprintStatus {
        // Respect administrative locks
        if let Some(status) = current_status
            && (status == BlueprintStatus::Draft || status == BlueprintStatus::Proposed)
        {
            return status;
        }

        if task_statuses.is_empty() {
            return current_status.unwrap_or(BlueprintStatus::Draft);
        }

        // If all tasks are completed or deprecated, the blueprint is verified
        if task_statuses
            .iter()
            .all(|s| *s == TaskStatus::Completed || *s == TaskStatus::Deprecated)
        {
            return BlueprintStatus::Verified;
        }

        // If any task has started or is ready to start, the blueprint is in implementation
        // (Includes READY, IN_PROGRESS, REVIEW, PROPOSED, VERIFIED, COMPLETED)
        if task_statuses.iter().any(|s| {
            *s == TaskStatus::Ready
                || *s == TaskStatus::InProgress
                || *s == TaskStatus::Review
                || *s == TaskStatus::Proposed
                || *s == TaskStatus::Verified
                || *s == TaskStatus::Completed
        }) {
            return BlueprintStatus::Implementation;
        }

        // Default to the administratively set status if implementation hasn't started
        current_status.unwrap_or(BlueprintStatus::Draft)
    }
}
