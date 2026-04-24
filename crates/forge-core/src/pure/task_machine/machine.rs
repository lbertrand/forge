use crate::pure::task_machine::role::AgentRole;
use crate::pure::task_machine::status::TaskStatus;

pub struct TaskMachine;

impl TaskMachine {
    /// Validates if a transition from `from` to `to` by `role` is legal.
    pub fn is_transition_legal(from: TaskStatus, to: TaskStatus, role: Option<AgentRole>) -> bool {
        if from == to {
            return true;
        }

        // Governor escape hatches
        if matches!(role, Some(AgentRole::Governor))
            && matches!(to, TaskStatus::Deprecated | TaskStatus::DeadLetter)
        {
            return true;
        }

        match (from, to) {
            (TaskStatus::Pending, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Ready, TaskStatus::InProgress) => matches!(role, Some(AgentRole::Foreman)),
            (TaskStatus::InProgress, TaskStatus::Review) => {
                matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::InProgress, TaskStatus::Ready) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::InProgress, TaskStatus::Stuck) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Review, TaskStatus::Proposed) => matches!(role, Some(AgentRole::Chief)),
            (TaskStatus::Review, TaskStatus::Ready) => {
                matches!(role, Some(AgentRole::Chief)) || matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Proposed, TaskStatus::Approved) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Proposed, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Proposed, TaskStatus::Stuck) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Proposed, TaskStatus::InProgress) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Stuck, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Stuck, TaskStatus::InProgress) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Approved, TaskStatus::Completed) => {
                matches!(role, Some(AgentRole::Governor))
            }
            _ => false,
        }
    }
}
