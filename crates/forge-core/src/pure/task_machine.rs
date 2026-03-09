use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentRole {
    Foreman,
    Smith,
    Inspector,
    Auditor,
    Analyst,
    Planner,
}

impl std::fmt::Display for AgentRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            AgentRole::Foreman => "FOREMAN",
            AgentRole::Smith => "SMITH",
            AgentRole::Inspector => "INSPECTOR",
            AgentRole::Auditor => "AUDITOR",
            AgentRole::Analyst => "ANALYST",
            AgentRole::Planner => "PLANNER",
        };
        write!(f, "{}", s)
    }
}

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
pub enum ProposalStatus {
    #[default]
    Proposed,
    Approved,
    Integrated,
    Rejected,
}

impl std::fmt::Display for ProposalStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            ProposalStatus::Proposed => "PROPOSED",
            ProposalStatus::Approved => "APPROVED",
            ProposalStatus::Integrated => "INTEGRATED",
            ProposalStatus::Rejected => "REJECTED",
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
        assert_eq!(ProjectPhase::Implementation.to_string(), "IMPLEMENTATION");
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

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn prove_blueprint_status_rank_boundaries() {
        let status: BlueprintStatus = kani::any();
        let r = status.rank();
        assert!(r >= 0 && r <= 5);
    }

    #[kani::proof]
    fn prove_blueprint_status_finality() {
        let status: BlueprintStatus = kani::any();
        if status != BlueprintStatus::Deprecated {
            assert!(status.rank() < BlueprintStatus::Deprecated.rank());
        }
    }

    #[kani::proof]
    fn prove_task_status_valid_range() {
        let status: TaskStatus = kani::any();
        let r = match status {
            TaskStatus::Pending => 0,
            TaskStatus::Ready => 1,
            TaskStatus::InProgress => 2,
            TaskStatus::Review => 3,
            TaskStatus::Approved => 4,
            TaskStatus::Completed => 5,
            TaskStatus::Stuck => 6,
            TaskStatus::Deprecated => 7,
            TaskStatus::DeadLetter => 8,
        };
        assert!(r >= 0 && r <= 8);
    }

    impl kani::Arbitrary for BlueprintStatus {
        fn any() -> Self {
            match kani::any::<u8>() % 6 {
                0 => BlueprintStatus::Draft,
                1 => BlueprintStatus::Proposed,
                2 => BlueprintStatus::Approved,
                3 => BlueprintStatus::Implementation,
                4 => BlueprintStatus::Verified,
                _ => BlueprintStatus::Deprecated,
            }
        }
    }

    impl kani::Arbitrary for TaskStatus {
        fn any() -> Self {
            match kani::any::<u8>() % 9 {
                0 => TaskStatus::Pending,
                1 => TaskStatus::Ready,
                2 => TaskStatus::InProgress,
                3 => TaskStatus::Review,
                4 => TaskStatus::Approved,
                5 => TaskStatus::Completed,
                6 => TaskStatus::Stuck,
                7 => TaskStatus::Deprecated,
                _ => TaskStatus::DeadLetter,
            }
        }
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    impl proptest::arbitrary::Arbitrary for AgentRole {
        type Parameters = ();
        type Strategy = proptest::strategy::BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            prop_oneof![
                Just(AgentRole::Foreman),
                Just(AgentRole::Smith),
                Just(AgentRole::Inspector),
                Just(AgentRole::Auditor),
                Just(AgentRole::Analyst),
                Just(AgentRole::Planner),
            ]
            .boxed()
        }
    }

    proptest! {
        #[test]
        fn test_task_status_serialization_roundtrip(status in any::<TaskStatus>()) {
            let serialized = serde_json::to_string(&status).unwrap();
            let deserialized: TaskStatus = serde_json::from_str(&serialized).unwrap();
            assert_eq!(status, deserialized);
        }

        #[test]
        fn test_blueprint_status_serialization_roundtrip(status in any::<BlueprintStatus>()) {
            let serialized = serde_json::to_string(&status).unwrap();
            let deserialized: BlueprintStatus = serde_json::from_str(&serialized).unwrap();
            assert_eq!(status, deserialized);
        }
    }

    impl Arbitrary for TaskStatus {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            prop_oneof![
                Just(TaskStatus::Pending),
                Just(TaskStatus::Ready),
                Just(TaskStatus::InProgress),
                Just(TaskStatus::Review),
                Just(TaskStatus::Approved),
                Just(TaskStatus::Completed),
                Just(TaskStatus::Stuck),
                Just(TaskStatus::Deprecated),
                Just(TaskStatus::DeadLetter),
            ]
            .boxed()
        }
    }

    impl Arbitrary for BlueprintStatus {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            prop_oneof![
                Just(BlueprintStatus::Draft),
                Just(BlueprintStatus::Proposed),
                Just(BlueprintStatus::Approved),
                Just(BlueprintStatus::Implementation),
                Just(BlueprintStatus::Verified),
                Just(BlueprintStatus::Deprecated),
            ]
            .boxed()
        }
    }

    impl Arbitrary for ProposalStatus {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            prop_oneof![
                Just(ProposalStatus::Proposed),
                Just(ProposalStatus::Approved),
                Just(ProposalStatus::Integrated),
                Just(ProposalStatus::Rejected),
            ]
            .boxed()
        }
    }
}
