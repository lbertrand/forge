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
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub timestamp_secs: u64,
    pub verdict: String,
    pub details: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Lesson {
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub timestamp_secs: u64,
    pub insight: String,
    pub category: String, // e.g., "technical", "procedural", "environment"
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Checkpoint {
    #[serde(default)]
    pub timestamp_secs: u64,
    pub phase: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ErrorContext {
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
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
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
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

    /// Performs a deep merge of another pulse state into this one.
    pub fn patch(&mut self, other: TaskPulse) {
        if other.lease.is_some() {
            self.lease = other.lease;
        }

        if let Some(other_context) = other.context {
            let mut current = self.context.take().unwrap_or_default();
            if !other_context.current_phase.is_empty() {
                current.current_phase = other_context.current_phase;
            }
            if other_context.assigned_role.is_some() {
                current.assigned_role = other_context.assigned_role;
            }
            if !other_context.completed_steps.is_empty() {
                for step in other_context.completed_steps {
                    if !current.completed_steps.contains(&step) {
                        current.completed_steps.push(step);
                    }
                }
            }
            if !other_context.planned_steps.is_empty() {
                current.planned_steps = other_context.planned_steps;
            }
            if other_context.last_error.is_some() {
                current.last_error = other_context.last_error;
            }
            current.failure_count = other_context.failure_count;
            self.context = Some(current);
        }

        for cp in other.checkpoints {
            if !self.checkpoints.iter().any(|existing| {
                existing.phase == cp.phase
                    && existing.description == cp.description
                    && existing.data == cp.data
            }) {
                self.checkpoints.push(cp);
            }
        }
        for l in other.memory {
            if !self.memory.iter().any(|existing| {
                existing.agent == l.agent
                    && existing.insight == l.insight
                    && existing.category == l.category
            }) {
                self.memory.push(l);
            }
        }
        for f in other.findings {
            if !self.findings.iter().any(|existing| {
                existing.agent == f.agent
                    && existing.verdict == f.verdict
                    && existing.details == f.details
                    && existing.data == f.data
            }) {
                self.findings.push(f);
            }
        }

        if other.review.is_some() {
            self.review = other.review;
        }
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
