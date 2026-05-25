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
        if spec_statuses.contains(&SpecificationStatus::Implementation) {
            return ProjectPhase::Implementation;
        }

        // If all specifications are in Draft phase, the project is in Vision phase
        if spec_statuses
            .iter()
            .all(|s| *s == SpecificationStatus::Draft)
        {
            return ProjectPhase::Vision;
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

        // If all tasks are completed or deprecated, the blueprint is verified or deprecated
        if task_statuses
            .iter()
            .all(|s| *s == TaskStatus::Completed || *s == TaskStatus::Deprecated)
        {
            // If ALL are deprecated, the blueprint is deprecated.
            // Otherwise, it's verified (since at least one completed task exists).
            if task_statuses.iter().all(|s| *s == TaskStatus::Deprecated) {
                return BlueprintStatus::Deprecated;
            }
            return BlueprintStatus::Verified;
        }

        // If any task has started or is ready to start, the blueprint is in implementation
        if task_statuses.iter().any(|s| {
            *s == TaskStatus::Ready
                || *s == TaskStatus::InProgress
                || *s == TaskStatus::Review
                || *s == TaskStatus::Proposed
                || *s == TaskStatus::Approved
                || *s == TaskStatus::Completed
                || *s == TaskStatus::Stuck
                || *s == TaskStatus::DeadLetter
        }) {
            return BlueprintStatus::Implementation;
        }

        // Default to Approved if tasks exist but implementation hasn't started (e.g. all Pending)
        current_status.unwrap_or(BlueprintStatus::Approved)
    }

    /// Resolves the effective status of a task using pulse primacy (RE-16).
    pub fn resolve_task_status(
        pulse_status: Option<TaskStatus>,
        file_status: TaskStatus,
    ) -> TaskStatus {
        pulse_status.unwrap_or(file_status)
    }

    /// Computes the status of a specification based on its constituent blueprints.
    pub fn compute_specification_status(
        blueprint_statuses: &[BlueprintStatus],
        current_status: Option<SpecificationStatus>,
    ) -> SpecificationStatus {
        if blueprint_statuses.is_empty() {
            return current_status.unwrap_or(SpecificationStatus::Draft);
        }

        let mut min_rank = i32::MAX;
        let mut min_status = SpecificationStatus::Deprecated;

        for &bp_status in blueprint_statuses {
            let spec_equiv = match bp_status {
                BlueprintStatus::Draft => SpecificationStatus::Draft,
                BlueprintStatus::Proposed => SpecificationStatus::Proposed,
                BlueprintStatus::Approved => SpecificationStatus::Approved,
                BlueprintStatus::Implementation => SpecificationStatus::Implementation,
                BlueprintStatus::Verified => SpecificationStatus::Verified,
                BlueprintStatus::Deprecated => SpecificationStatus::Deprecated,
            };

            if spec_equiv.rank() < min_rank {
                min_rank = spec_equiv.rank();
                min_status = spec_equiv;
            }
        }

        min_status
    }
}
