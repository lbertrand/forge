use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskStatus {
    #[default]
    Pending,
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

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectPhase {
    #[default]
    Bootstrapping,
    Vision,
    Planning,
    Implementation,
    Review,
    Stabilization,
    Idle,
}

impl std::fmt::Display for ProjectPhase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            ProjectPhase::Bootstrapping => "BOOTSTRAPPING",
            ProjectPhase::Vision => "VISION",
            ProjectPhase::Planning => "PLANNING",
            ProjectPhase::Implementation => "IMPLEMENTATION",
            ProjectPhase::Review => "REVIEW",
            ProjectPhase::Stabilization => "STABILIZATION",
            ProjectPhase::Idle => "IDLE",
        };
        write!(f, "{}", s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_display() {
        assert_eq!(TaskStatus::Pending.to_string(), "PENDING");
        assert_eq!(TaskStatus::Ready.to_string(), "READY");
        assert_eq!(TaskStatus::InProgress.to_string(), "IN_PROGRESS");
        assert_eq!(TaskStatus::Review.to_string(), "REVIEW");
        assert_eq!(TaskStatus::Approved.to_string(), "APPROVED");
        assert_eq!(TaskStatus::Completed.to_string(), "COMPLETED");
        assert_eq!(TaskStatus::Stuck.to_string(), "STUCK");
        assert_eq!(TaskStatus::Deprecated.to_string(), "DEPRECATED");
        assert_eq!(TaskStatus::DeadLetter.to_string(), "DEAD-LETTER");

        assert_eq!(BlueprintStatus::Draft.to_string(), "DRAFT");
        assert_eq!(BlueprintStatus::Proposed.to_string(), "PROPOSED");
        assert_eq!(BlueprintStatus::Approved.to_string(), "APPROVED");
        assert_eq!(
            BlueprintStatus::Implementation.to_string(),
            "IMPLEMENTATION"
        );
        assert_eq!(BlueprintStatus::Verified.to_string(), "VERIFIED");
        assert_eq!(BlueprintStatus::Deprecated.to_string(), "DEPRECATED");

        assert_eq!(ProjectPhase::Bootstrapping.to_string(), "BOOTSTRAPPING");
        assert_eq!(ProjectPhase::Vision.to_string(), "VISION");
        assert_eq!(ProjectPhase::Planning.to_string(), "PLANNING");
        assert_eq!(
            ProjectPhase::Implementation.to_string(),
            "IMPLEMENTATION"
        );
        assert_eq!(ProjectPhase::Review.to_string(), "REVIEW");
        assert_eq!(ProjectPhase::Stabilization.to_string(), "STABILIZATION");
        assert_eq!(ProjectPhase::Idle.to_string(), "IDLE");
    }

    #[test]
    fn test_rankings() {
        assert!(BlueprintStatus::Draft.rank() < BlueprintStatus::Verified.rank());
        assert_eq!(BlueprintStatus::Deprecated.rank(), 5);
    }
}
