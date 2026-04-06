use crate::pure::task_machine::TaskStatus;
use crate::registry::pulse::ErrorContext;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct DependencyAnalysis {
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ImplementationState {
    pub untracked_modified_files: Vec<String>,
    pub last_diff: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct VerificationCheck {
    pub logic_consistent: bool,
    pub ears_satisfiable: bool,
    pub infrastructure_blockers: bool,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Crisis {
    pub global_id: String,
    pub status: TaskStatus,
    pub failure_count: u32,
    pub title: String,
    pub dependency_analysis: DependencyAnalysis,
    pub error_history: Vec<ErrorContext>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation_state: Option<ImplementationState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_check: Option<VerificationCheck>,
}
