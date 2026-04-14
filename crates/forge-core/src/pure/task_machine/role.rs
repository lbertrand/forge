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
    Chief,
    Governor,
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
            AgentRole::Chief => "CHIEF",
            AgentRole::Governor => "GOVERNOR",
        };
        write!(f, "{}", s)
    }
}
