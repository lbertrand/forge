use crate::pure::task_machine::AgentRole;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ReviewPackage {
    pub summary: String,
    pub traceability: std::collections::BTreeMap<String, String>,
    pub quality_gates: std::collections::BTreeMap<String, String>,
    pub verdict: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Finding {
    pub agent: String,
    pub timestamp_secs: u64,
    pub verdict: String,
    pub details: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Lesson {
    pub agent: String,
    pub timestamp_secs: u64,
    pub insight: String,
    pub category: String, // e.g., "technical", "procedural", "environment"
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Checkpoint {
    pub timestamp_secs: u64,
    pub phase: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ErrorContext {
    pub agent: String,
    pub timestamp_secs: u64,
    pub message: String,
    pub retry_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostic_data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct PulseContext {
    #[serde(default)]
    pub current_phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_role: Option<AgentRole>,
    #[serde(default)]
    pub completed_steps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<ErrorContext>,
    #[serde(default)]
    pub planned_steps: Vec<String>,
    #[serde(default)]
    pub failure_count: u32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Lease {
    pub agent: String,
    pub expires_at_secs: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct TaskPulse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<Lease>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<PulseContext>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checkpoints: Vec<Checkpoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memory: Vec<Lesson>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<ReviewPackage>,
}

impl TaskPulse {
    pub fn read(project_root: &Path, task_id: &str) -> Result<Self> {
        let path = project_root
            .join("forge/.runtime/pulses")
            .join(format!("{}.json", task_id));
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path)?;
        let pulse = serde_json::from_str(&content)?;
        Ok(pulse)
    }

    pub fn write(&self, project_root: &Path, task_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/pulses");
        std::fs::create_dir_all(&pulse_dir)?;
        let path = pulse_dir.join(format!("{}.json", task_id));
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn delete(project_root: &Path, task_id: &str) -> Result<()> {
        let path = project_root
            .join("forge/.runtime/pulses")
            .join(format!("{}.json", task_id));
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}
