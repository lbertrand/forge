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
        let pulse_dir = project_root.join("forge/.runtime/pulses");
        let toon_path = pulse_dir.join(format!("{}.toon", task_id));
        let json_path = pulse_dir.join(format!("{}.json", task_id));

        let (path, is_toon) = if toon_path.exists() {
            (toon_path, true)
        } else if json_path.exists() {
            (json_path, false)
        } else {
            return Ok(Self::default());
        };

        let content = std::fs::read_to_string(&path)?;
        let pulse = if is_toon {
            toon_format::decode_default(&content)?
        } else {
            serde_json::from_str(&content)?
        };
        Ok(pulse)
    }

    pub fn write(&self, project_root: &Path, task_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/pulses");
        std::fs::create_dir_all(&pulse_dir)?;

        let toon_path = pulse_dir.join(format!("{}.toon", task_id));
        let json_path = pulse_dir.join(format!("{}.json", task_id));

        let (path, is_toon) = if toon_path.exists() {
            (toon_path, true)
        } else if json_path.exists() {
            (json_path, false)
        } else {
            // New pulse, prefer JSON for stability with complex nested structures
            (json_path, false)
        };

        let content = if is_toon {
            toon_format::encode_default(self)?
        } else {
            let mut s = serde_json::to_string_pretty(self)?;
            s.push('\n');
            s
        };
        std::fs::write(&path, content)?;
        Ok(())
    }

    /// Performs a deep merge of another pulse state into this one.
    pub fn patch(&mut self, other: TaskPulse) {
        if other.lease.is_some() {
            self.lease = other.lease;
        }

        let mut current_context = self.context.take().unwrap_or_default();
        if let Some(other_context) = other.context {
            if !other_context.current_phase.is_empty() {
                current_context.current_phase = other_context.current_phase;
            }
            if other_context.assigned_role.is_some() {
                current_context.assigned_role = other_context.assigned_role;
            }
            // Merge completed_steps
            for step in other_context.completed_steps {
                if !current_context.completed_steps.contains(&step) {
                    current_context.completed_steps.push(step);
                }
            }
            if !other_context.planned_steps.is_empty() {
                current_context.planned_steps = other_context.planned_steps;
            }
            if other_context.last_error.is_some() {
                current_context.last_error = other_context.last_error;
            }
            current_context.failure_count = other_context.failure_count;
        }
        // Always deduplicate completed_steps
        let mut unique_steps = Vec::new();
        for step in current_context.completed_steps {
            if !unique_steps.contains(&step) {
                unique_steps.push(step);
            }
        }
        current_context.completed_steps = unique_steps;
        self.context = Some(current_context);

        // Merge and deduplicate checkpoints
        for cp in other.checkpoints {
            if !self.checkpoints.iter().any(|existing| {
                existing.phase == cp.phase
                    && existing.description == cp.description
                    && existing.data == cp.data
            }) {
                self.checkpoints.push(cp);
            }
        }
        // Deduplicate existing checkpoints
        let mut unique_checkpoints: Vec<Checkpoint> = Vec::new();
        for cp in self.checkpoints.drain(..) {
            if !unique_checkpoints.iter().any(|existing| {
                existing.phase == cp.phase
                    && existing.description == cp.description
                    && existing.data == cp.data
            }) {
                unique_checkpoints.push(cp);
            }
        }
        self.checkpoints = unique_checkpoints;

        // Merge and deduplicate memory (lessons)
        for l in other.memory {
            if !self.memory.iter().any(|existing| {
                existing.agent == l.agent
                    && existing.insight == l.insight
                    && existing.category == l.category
            }) {
                self.memory.push(l);
            }
        }
        // Deduplicate existing memory
        let mut unique_memory: Vec<Lesson> = Vec::new();
        for l in self.memory.drain(..) {
            if !unique_memory.iter().any(|existing| {
                existing.agent == l.agent
                    && existing.insight == l.insight
                    && existing.category == l.category
            }) {
                unique_memory.push(l);
            }
        }
        self.memory = unique_memory;

        // Merge and deduplicate findings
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
        // Deduplicate existing findings
        let mut unique_findings: Vec<Finding> = Vec::new();
        for f in self.findings.drain(..) {
            if !unique_findings.iter().any(|existing| {
                existing.agent == f.agent
                    && existing.verdict == f.verdict
                    && existing.details == f.details
                    && existing.data == f.data
            }) {
                unique_findings.push(f);
            }
        }
        self.findings = unique_findings;

        if other.review.is_some() {
            self.review = other.review;
        }
    }

    pub fn delete(project_root: &Path, task_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/pulses");
        let toon_path = pulse_dir.join(format!("{}.toon", task_id));
        let json_path = pulse_dir.join(format!("{}.json", task_id));

        if toon_path.exists() {
            std::fs::remove_file(toon_path)?;
        }
        if json_path.exists() {
            std::fs::remove_file(json_path)?;
        }
        Ok(())
    }
}
