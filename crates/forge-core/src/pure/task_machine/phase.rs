use serde::{Deserialize, Serialize};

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
