use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskStatus {
    #[default]
    Pending,
    Ready,
    InProgress,
    Review,
    Proposed,
    Approved,
    Completed,
    Stuck,
    Deprecated,
    #[serde(rename = "DEAD-LETTER")]
    DeadLetter,
}

impl TaskStatus {
    #[must_use]
    pub fn rank(&self) -> i32 {
        match self {
            TaskStatus::DeadLetter => -1, // Lowest, but still terminal
            TaskStatus::Stuck => 0,
            TaskStatus::Pending => 1,
            TaskStatus::Ready => 2,
            TaskStatus::InProgress => 3,
            TaskStatus::Review => 4,
            TaskStatus::Proposed => 5,
            TaskStatus::Approved => 6,
            TaskStatus::Completed => 7,
            TaskStatus::Deprecated => 8, // Final terminal state
        }
    }

    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            TaskStatus::Completed | TaskStatus::Deprecated | TaskStatus::DeadLetter
        )
    }

    #[must_use]
    pub fn is_not_terminal(&self) -> bool {
        !self.is_terminal()
    }
}

impl std::str::FromStr for TaskStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "PENDING" => Ok(TaskStatus::Pending),
            "READY" => Ok(TaskStatus::Ready),
            "IN_PROGRESS" => Ok(TaskStatus::InProgress),
            "REVIEW" => Ok(TaskStatus::Review),
            "PROPOSED" => Ok(TaskStatus::Proposed),
            "APPROVED" => Ok(TaskStatus::Approved),
            "COMPLETED" => Ok(TaskStatus::Completed),
            "STUCK" => Ok(TaskStatus::Stuck),
            "DEPRECATED" => Ok(TaskStatus::Deprecated),
            "DEAD-LETTER" => Ok(TaskStatus::DeadLetter),
            _ => Err(format!("Unknown TaskStatus: {s}")),
        }
    }
}

impl std::fmt::Display for TaskStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            TaskStatus::Pending => "PENDING",
            TaskStatus::Ready => "READY",
            TaskStatus::InProgress => "IN_PROGRESS",
            TaskStatus::Review => "REVIEW",
            TaskStatus::Proposed => "PROPOSED",
            TaskStatus::Approved => "APPROVED",
            TaskStatus::Completed => "COMPLETED",
            TaskStatus::Stuck => "STUCK",
            TaskStatus::Deprecated => "DEPRECATED",
            TaskStatus::DeadLetter => "DEAD-LETTER",
        };
        write!(f, "{s}")
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VisionStatus {
    #[default]
    Draft,
    Proposed,
    Approved,
}

impl std::fmt::Display for VisionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            VisionStatus::Draft => "DRAFT",
            VisionStatus::Proposed => "PROPOSED",
            VisionStatus::Approved => "APPROVED",
        };
        write!(f, "{s}")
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
        write!(f, "{s}")
    }
}

impl BlueprintStatus {
    #[must_use]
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

impl From<BlueprintStatus> for SpecificationStatus {
    fn from(status: BlueprintStatus) -> Self {
        match status {
            BlueprintStatus::Draft => SpecificationStatus::Draft,
            BlueprintStatus::Proposed => SpecificationStatus::Proposed,
            BlueprintStatus::Approved => SpecificationStatus::Approved,
            BlueprintStatus::Implementation => SpecificationStatus::Implementation,
            BlueprintStatus::Verified => SpecificationStatus::Verified,
            BlueprintStatus::Deprecated => SpecificationStatus::Deprecated,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpecificationStatus {
    #[default]
    Draft,
    Proposed,
    Approved,
    Implementation,
    Verified,
    Deprecated,
}

impl std::fmt::Display for SpecificationStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            SpecificationStatus::Draft => "DRAFT",
            SpecificationStatus::Proposed => "PROPOSED",
            SpecificationStatus::Approved => "APPROVED",
            SpecificationStatus::Implementation => "IMPLEMENTATION",
            SpecificationStatus::Verified => "VERIFIED",
            SpecificationStatus::Deprecated => "DEPRECATED",
        };
        write!(f, "{s}")
    }
}

impl SpecificationStatus {
    #[must_use]
    pub fn rank(&self) -> i32 {
        match self {
            SpecificationStatus::Draft => 0,
            SpecificationStatus::Proposed => 1,
            SpecificationStatus::Approved => 2,
            SpecificationStatus::Implementation => 3,
            SpecificationStatus::Verified => 4,
            SpecificationStatus::Deprecated => 5,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PulsePhase {
    #[default]
    Idle,
    Implementation,
    InspectionPending,
    Inspection,
    AuditPending,
    Audit,
    ReviewPending,
    Review,
    ReworkRequired,
    Proposed,
}

impl PulsePhase {
    #[must_use]
    pub fn active_role(&self) -> super::AgentRole {
        match self {
            PulsePhase::Idle => super::AgentRole::Foreman,
            PulsePhase::Implementation => super::AgentRole::Smith,
            PulsePhase::InspectionPending | PulsePhase::Inspection => super::AgentRole::Inspector,
            PulsePhase::AuditPending | PulsePhase::Audit => super::AgentRole::Auditor,
            PulsePhase::Review => super::AgentRole::Chief,
            PulsePhase::Proposed => super::AgentRole::Chief,
            PulsePhase::ReworkRequired => super::AgentRole::Smith,
            _ => super::AgentRole::Foreman,
        }
    }

    #[must_use]
    pub fn is_compatible_with_status(&self, status: TaskStatus) -> bool {
        match status {
            TaskStatus::InProgress => matches!(
                self,
                PulsePhase::Implementation
                    | PulsePhase::InspectionPending
                    | PulsePhase::Inspection
                    | PulsePhase::AuditPending
                    | PulsePhase::Audit
                    | PulsePhase::ReviewPending
                    | PulsePhase::ReworkRequired
            ),
            TaskStatus::Review => matches!(self, PulsePhase::Review | PulsePhase::ReviewPending),
            TaskStatus::Proposed => matches!(self, PulsePhase::Proposed),
            TaskStatus::Ready | TaskStatus::Pending => {
                matches!(self, PulsePhase::Idle | PulsePhase::ReworkRequired)
            }
            TaskStatus::Stuck => matches!(self, PulsePhase::Idle | PulsePhase::ReworkRequired),
            TaskStatus::Approved
            | TaskStatus::Completed
            | TaskStatus::Deprecated
            | TaskStatus::DeadLetter => matches!(self, PulsePhase::Idle),
        }
    }
}

impl std::fmt::Display for PulsePhase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            PulsePhase::Idle => "IDLE",
            PulsePhase::Implementation => "IMPLEMENTATION",
            PulsePhase::InspectionPending => "INSPECTION_PENDING",
            PulsePhase::Inspection => "INSPECTION",
            PulsePhase::AuditPending => "AUDIT_PENDING",
            PulsePhase::Audit => "AUDIT",
            PulsePhase::ReviewPending => "REVIEW_PENDING",
            PulsePhase::Review => "REVIEW",
            PulsePhase::ReworkRequired => "REWORK_REQUIRED",
            PulsePhase::Proposed => "PROPOSED",
        };
        write!(f, "{s}")
    }
}

impl std::str::FromStr for PulsePhase {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "IDLE" => Ok(PulsePhase::Idle),
            "IMPLEMENTATION" => Ok(PulsePhase::Implementation),
            "INSPECTION_PENDING" => Ok(PulsePhase::InspectionPending),
            "INSPECTION" => Ok(PulsePhase::Inspection),
            "AUDIT_PENDING" => Ok(PulsePhase::AuditPending),
            "AUDIT" => Ok(PulsePhase::Audit),
            "REVIEW_PENDING" => Ok(PulsePhase::ReviewPending),
            "REVIEW" => Ok(PulsePhase::Review),
            "REWORK_REQUIRED" => Ok(PulsePhase::ReworkRequired),
            "PROPOSED" => Ok(PulsePhase::Proposed),
            _ => Err(format!("Unknown PulsePhase: {s}")),
        }
    }
}
