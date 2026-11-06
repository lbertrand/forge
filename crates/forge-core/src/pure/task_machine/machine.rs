use crate::pure::task_machine::role::AgentRole;
use crate::pure::task_machine::status::{PulsePhase, TaskStatus};

pub struct TaskMachine;

impl TaskMachine {
    /// Validates if a transition from `from` to `to` by `role` is legal.
    #[must_use]
    pub fn is_transition_legal(from: TaskStatus, to: TaskStatus, role: Option<AgentRole>) -> bool {
        if from == to {
            return true;
        }

        // Governor and Planner escape hatches
        if (matches!(role, Some(AgentRole::Governor)) || matches!(role, Some(AgentRole::Planner)))
            && matches!(to, TaskStatus::Deprecated)
        {
            return true;
        }

        // Governor, Planner, and Foreman DeadLetter resurrection escape hatch (S0012 2.3)
        if (matches!(role, Some(AgentRole::Governor))
            || matches!(role, Some(AgentRole::Planner))
            || matches!(role, Some(AgentRole::Foreman)))
            && from == TaskStatus::DeadLetter
            && matches!(
                to,
                TaskStatus::Proposed | TaskStatus::Pending | TaskStatus::Ready
            )
        {
            return true;
        }

        // Governor-only escape hatches
        if matches!(role, Some(AgentRole::Governor))
            && matches!(to, TaskStatus::DeadLetter | TaskStatus::Stuck)
        {
            return true;
        }

        match (from, to) {
            (TaskStatus::Pending, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Ready, TaskStatus::InProgress) => matches!(role, Some(AgentRole::Foreman)),
            (TaskStatus::Ready, TaskStatus::Stuck) => {
                matches!(role, Some(AgentRole::Governor))
                    || matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::InProgress | TaskStatus::Ready, TaskStatus::Review) => {
                matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::InProgress, TaskStatus::Ready) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::InProgress, TaskStatus::Stuck) => {
                matches!(role, Some(AgentRole::Governor))
                    || matches!(role, Some(AgentRole::Foreman))
            }
            (
                TaskStatus::Review | TaskStatus::InProgress | TaskStatus::Ready,
                TaskStatus::Proposed,
            ) => {
                matches!(role, Some(AgentRole::Chief))
            }
            (TaskStatus::Review, TaskStatus::Ready) => {
                matches!(role, Some(AgentRole::Chief)) || matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Proposed, TaskStatus::Approved) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Proposed, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Proposed, TaskStatus::Stuck) => {
                matches!(role, Some(AgentRole::Governor))
                    || matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::Proposed, TaskStatus::InProgress) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Stuck, TaskStatus::Ready) => {
                matches!(role, Some(AgentRole::Governor))
                    || matches!(role, Some(AgentRole::Planner))
                    || matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::Stuck, TaskStatus::InProgress) => {
                matches!(role, Some(AgentRole::Governor))
                    || matches!(role, Some(AgentRole::Planner))
                    || matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::Approved, TaskStatus::Completed) => {
                matches!(role, Some(AgentRole::Governor))
                    || matches!(role, Some(AgentRole::Integrator))
            }
            _ => false,
        }
    }
}

pub struct PulseMachine;

impl PulseMachine {
    /// Validates if a transition between pulse phases by `role` is legal.
    #[must_use]
    pub fn is_phase_transition_legal(
        from: PulsePhase,
        to: PulsePhase,
        role: Option<AgentRole>,
    ) -> bool {
        if from == to {
            return true;
        }

        // Facility Authority Escape Hatches
        if matches!(role, Some(AgentRole::Governor)) {
            return true;
        }

        // Recovery/Reset (Planner and Foreman)
        if matches!(to, PulsePhase::Idle)
            && (matches!(role, Some(AgentRole::Planner))
                || matches!(role, Some(AgentRole::Foreman)))
        {
            return true;
        }

        if matches!(to, PulsePhase::Implementation)
            && (matches!(role, Some(AgentRole::Governor))
                || matches!(role, Some(AgentRole::Planner)))
        {
            return true;
        }

        match (from, to) {
            // Initial state transitions and Foreman recovery transitions
            (
                PulsePhase::Idle,
                PulsePhase::Implementation
                | PulsePhase::InspectionPending
                | PulsePhase::Inspection
                | PulsePhase::AuditPending
                | PulsePhase::Audit
                | PulsePhase::ReviewPending
                | PulsePhase::Review,
            ) => {
                matches!(role, Some(AgentRole::Foreman))
            }

            // Smith loop
            (
                PulsePhase::Implementation,
                PulsePhase::InspectionPending | PulsePhase::Inspection,
            ) => {
                matches!(role, Some(AgentRole::Smith))
            }
            (PulsePhase::InspectionPending, PulsePhase::Inspection) => {
                matches!(role, Some(AgentRole::Foreman))
                    || matches!(role, Some(AgentRole::Inspector))
            }

            // Inspector loop
            (
                PulsePhase::Inspection | PulsePhase::InspectionPending,
                PulsePhase::AuditPending | PulsePhase::Audit,
            ) => {
                matches!(role, Some(AgentRole::Inspector))
            }
            (
                PulsePhase::Inspection | PulsePhase::InspectionPending,
                PulsePhase::ReworkRequired,
            ) => {
                matches!(role, Some(AgentRole::Inspector))
                    || matches!(role, Some(AgentRole::Foreman))
            }
            (PulsePhase::AuditPending, PulsePhase::Audit) => {
                matches!(role, Some(AgentRole::Foreman)) || matches!(role, Some(AgentRole::Auditor))
            }

            // Auditor loop
            (
                PulsePhase::Audit | PulsePhase::AuditPending,
                PulsePhase::ReviewPending | PulsePhase::Review,
            ) => {
                matches!(role, Some(AgentRole::Auditor))
            }
            (PulsePhase::Audit | PulsePhase::AuditPending, PulsePhase::ReworkRequired) => {
                matches!(role, Some(AgentRole::Auditor)) || matches!(role, Some(AgentRole::Foreman))
            }
            (PulsePhase::ReviewPending, PulsePhase::Review) => {
                matches!(role, Some(AgentRole::Foreman)) || matches!(role, Some(AgentRole::Chief))
            }

            // Chief loop
            (PulsePhase::Review | PulsePhase::ReviewPending, PulsePhase::Proposed) => {
                matches!(role, Some(AgentRole::Chief))
            }
            (PulsePhase::Review | PulsePhase::ReviewPending, PulsePhase::ReworkRequired) => {
                matches!(role, Some(AgentRole::Chief)) || matches!(role, Some(AgentRole::Foreman))
            }

            // Rework loop
            (PulsePhase::ReworkRequired, PulsePhase::Implementation) => {
                matches!(role, Some(AgentRole::Foreman)) || matches!(role, Some(AgentRole::Smith))
            }
            (PulsePhase::ReworkRequired, PulsePhase::InspectionPending) => {
                matches!(role, Some(AgentRole::Smith))
            }
            (PulsePhase::Proposed, PulsePhase::ReworkRequired) => {
                matches!(role, Some(AgentRole::Governor))
            }

            _ => false,
        }
    }
}
