use crate::pure::task_machine::role::AgentRole;
use crate::pure::task_machine::status::TaskStatus;

pub struct TaskMachine;

impl TaskMachine {
    /// Validates if a transition from `from` to `to` by `role` is legal.
    pub fn is_transition_legal(from: TaskStatus, to: TaskStatus, role: Option<AgentRole>) -> bool {
        // Any status can go to DEPRECATED or DEAD-LETTER if Governor
        if matches!(to, TaskStatus::Deprecated | TaskStatus::DeadLetter)
            && matches!(role, Some(AgentRole::Governor))
        {
            return true;
        }

        match (from, to) {
            (TaskStatus::Pending, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Ready, TaskStatus::InProgress) => matches!(role, Some(AgentRole::Foreman)),
            (TaskStatus::InProgress, TaskStatus::Review) => {
                matches!(role, Some(AgentRole::Foreman))
            }
            (TaskStatus::InProgress, TaskStatus::Stuck) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Review, TaskStatus::Proposed) => matches!(role, Some(AgentRole::Chief)),
            (TaskStatus::Review, TaskStatus::Ready) => matches!(role, Some(AgentRole::Chief)),
            (TaskStatus::Proposed, TaskStatus::Approved) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Proposed, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Proposed, TaskStatus::Stuck) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Stuck, TaskStatus::Ready) => matches!(role, Some(AgentRole::Governor)),
            (TaskStatus::Stuck, TaskStatus::DeadLetter) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::DeadLetter, TaskStatus::Deprecated) => {
                matches!(role, Some(AgentRole::Governor))
            }
            (TaskStatus::Approved, TaskStatus::Completed) => true, // Allowed for forge merge (assumed)
            _ => false,
        }
    }
}
