use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskStatus {
    #[default]
    Pending,
    Proposed,
    Ready,
    InProgress,
    Review,
    Approved,
    Completed,
    Stuck,
    Deprecated,
    #[serde(rename = "DEAD-LETTER")]
    DeadLetter,
}

impl std::fmt::Display for TaskStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            TaskStatus::Pending => "PENDING",
            TaskStatus::Proposed => "PROPOSED",
            TaskStatus::Ready => "READY",
            TaskStatus::InProgress => "IN_PROGRESS",
            TaskStatus::Review => "REVIEW",
            TaskStatus::Approved => "APPROVED",
            TaskStatus::Completed => "COMPLETED",
            TaskStatus::Stuck => "STUCK",
            TaskStatus::Deprecated => "DEPRECATED",
            TaskStatus::DeadLetter => "DEAD-LETTER",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BlueprintStatus {
    #[default]
    Draft,
    Proposed,
    Approved,
    Implementation,
    Verified,
    Deprecated,
}

impl std::fmt::Display for BlueprintStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            BlueprintStatus::Draft => "DRAFT",
            BlueprintStatus::Proposed => "PROPOSED",
            BlueprintStatus::Approved => "APPROVED",
            BlueprintStatus::Implementation => "IMPLEMENTATION",
            BlueprintStatus::Verified => "VERIFIED",
            BlueprintStatus::Deprecated => "DEPRECATED",
        };
        write!(f, "{}", s)
    }
}

impl BlueprintStatus {
    pub fn rank(&self) -> i32 {
        match self {
            BlueprintStatus::Draft => 0,
            BlueprintStatus::Proposed => 1,
            BlueprintStatus::Approved => 2,
            BlueprintStatus::Implementation => 3,
            BlueprintStatus::Verified => 4,
            BlueprintStatus::Deprecated => 5,
        }
    }
}
