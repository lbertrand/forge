use crate::pure::task_machine::AgentRole;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ReviewPackage {
    pub summary: String,
    #[serde(default)]
    pub traceability: std::collections::BTreeMap<String, String>,
    #[serde(default)]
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::pure::task_machine::TaskStatus>,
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
    #[serde(default)]
    pub rework_count: u32,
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
    pub fn read(project_root: &Path, global_id: &str) -> Result<Self> {
        let pulse_dir = project_root.join("forge/.runtime/tasks").join(global_id);
        let json_path = pulse_dir.join("pulse.json");

        if json_path.exists() {
            let content = std::fs::read_to_string(&json_path)?;
            if !content.trim().is_empty() {
                let pulse = serde_json::from_str(&content)?;
                return Ok(pulse);
            }
        }

        // Try archive if not in active tasks (S0012 2.5, 2.9)
        let parts: Vec<&str> = global_id.split('-').collect();
        if parts.len() >= 3 {
            let (s_id, b_id, t_id) = (parts[0], parts[1], parts[2]);
            let archive_path = project_root
                .join("forge/archives/specifications")
                .join(s_id)
                .join("blueprints")
                .join(b_id)
                .join("tasks")
                .join(t_id)
                .join("pulse.json");

            if archive_path.exists() {
                let content = std::fs::read_to_string(&archive_path)?;
                if !content.trim().is_empty() {
                    let pulse = serde_json::from_str(&content)?;
                    return Ok(pulse);
                }
            }
        }

        Ok(Self::default())
    }

    pub fn write(&self, project_root: &Path, global_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/tasks").join(global_id);
        std::fs::create_dir_all(&pulse_dir)?;

        let json_path = pulse_dir.join("pulse.json");

        let tx = crate::transaction::AtomicTransaction::new(&json_path);

        tx.execute(|p: &mut TaskPulse| {
            *p = self.clone();
            Ok(())
        })?;

        Ok(())
    }

    pub fn write_patch(
        project_root: &Path,
        global_id: &str,
        patch: serde_json::Value,
    ) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/tasks").join(global_id);
        std::fs::create_dir_all(&pulse_dir)?;

        let json_path = pulse_dir.join("pulse.json");

        // RE-12: Strictly block status modifications in pulse patches.
        // Status changes MUST go through transition_task (Rule P-1).
        let is_status_mod = if let Some(obj) = patch.as_object() {
            obj.contains_key("status")
        } else if let Some(arr) = patch.as_array() {
            arr.iter().any(|op| {
                let path = op["path"].as_str().unwrap_or("");
                path == "/status"
                    || path == "/context/status"
                    || path.starts_with("/status/")
                    || path.starts_with("/context/status/")
            })
        } else {
            false
        };

        if is_status_mod {
            return Err(anyhow::anyhow!(
                "ACCESS_DENIED: status modification prohibited in patch_pulse. Use transition_task."
            ));
        }

        let tx = crate::transaction::AtomicTransaction::new(&json_path);
        tx.execute_patch(patch)?;

        Ok(())
    }

    /// Performs a deep merge of another pulse state into this one.
    /// Note: The status field is protected and can only be updated if the current
    /// status is None (initial state) or if it's the same status.
    /// All other transitions MUST go through transition_task.
    pub fn patch(&mut self, other: TaskPulse) {
        if other.lease.is_some() {
            self.lease = other.lease;
        }

        let mut current_context = self.context.take().unwrap_or_default();
        if let Some(other_context) = other.context {
            // Protect status field
            if let Some(pulse_status) = other_context.status {
                // Allow setting status if current is None,
                // OR if they match (no change),
                // OR if it's NOT terminal (implementation updates to READY/IN_PROGRESS are okay for status-less tasks)
                if current_context.status.is_none()
                    || current_context.status == Some(pulse_status)
                    || !pulse_status.is_terminal()
                {
                    current_context.status = Some(pulse_status);
                }
            }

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
            current_context.rework_count = other_context.rework_count;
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

    pub fn delete(project_root: &Path, global_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/tasks").join(global_id);
        let json_path = pulse_dir.join("pulse.json");

        if json_path.exists() {
            std::fs::remove_file(json_path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pure::task_machine::TaskStatus;
    use tempfile::tempdir;

    fn make_finding(agent: &str, verdict: &str, details: &str) -> Finding {
        Finding {
            agent: agent.to_string(),
            verdict: verdict.to_string(),
            details: details.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn test_patch_pulse_status_lock() {
        let temp = tempdir().unwrap();
        let global_id = "S0001-B001-T01";
        let pulse = TaskPulse {
            context: Some(PulseContext {
                status: Some(TaskStatus::InProgress),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(temp.path(), global_id).unwrap();

        // Attempt to bypass state machine via patch_pulse
        let patch = serde_json::json!([
            { "op": "replace", "path": "/context/status", "value": "COMPLETED" }
        ]);
        let res = TaskPulse::write_patch(temp.path(), global_id, patch);

        // This SHOULD fail but currently passes
        assert!(
            res.is_err(),
            "patch_pulse should reject status modifications"
        );
        assert!(res.unwrap_err().to_string().contains("ACCESS_DENIED"));
    }

    #[test]
    fn test_patch_pulse_status_protection_via_merge() {
        let mut base = TaskPulse {
            context: Some(PulseContext {
                status: Some(TaskStatus::InProgress),
                ..Default::default()
            }),
            ..Default::default()
        };
        let other = TaskPulse {
            context: Some(PulseContext {
                status: Some(TaskStatus::Completed),
                ..Default::default()
            }),
            ..Default::default()
        };

        base.patch(other);

        // Status should NOT have changed
        assert_eq!(base.context.unwrap().status, Some(TaskStatus::InProgress));
    }

    fn make_lesson(agent: &str, insight: &str, category: &str) -> Lesson {
        Lesson {
            agent: agent.to_string(),
            insight: insight.to_string(),
            category: category.to_string(),
            ..Default::default()
        }
    }

    fn make_checkpoint(phase: &str, description: &str) -> Checkpoint {
        Checkpoint {
            phase: phase.to_string(),
            description: description.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn test_read_returns_default_when_file_missing() {
        let temp = tempdir().unwrap();
        let pulse = TaskPulse::read(temp.path(), "S0001-B001-T01").unwrap();
        assert_eq!(pulse, TaskPulse::default());
    }

    #[test]
    fn test_read_returns_default_when_file_empty() {
        let temp = tempdir().unwrap();
        let pulse_dir = temp.path().join("forge/.runtime/tasks/S0001-B001-T01");
        std::fs::create_dir_all(&pulse_dir).unwrap();
        std::fs::write(pulse_dir.join("pulse.json"), "").unwrap();
        let pulse = TaskPulse::read(temp.path(), "S0001-B001-T01").unwrap();
        assert_eq!(pulse, TaskPulse::default());
    }

    #[test]
    fn test_write_and_read_roundtrip() {
        let temp = tempdir().unwrap();
        let pulse = TaskPulse {
            context: Some(PulseContext {
                current_phase: "IMPLEMENTATION".to_string(),
                failure_count: 2,
                ..Default::default()
            }),
            findings: vec![make_finding("AUDITOR", "FAIL", "coverage low")],
            ..Default::default()
        };
        pulse.write(temp.path(), "S0001-B001-T01").unwrap();
        let read_back = TaskPulse::read(temp.path(), "S0001-B001-T01").unwrap();
        assert_eq!(read_back.context.unwrap().failure_count, 2);
        assert_eq!(read_back.findings[0].verdict, "FAIL");
    }

    #[test]
    fn test_delete_removes_file() {
        let temp = tempdir().unwrap();
        let pulse = TaskPulse::default();
        pulse.write(temp.path(), "S0001-B001-T01").unwrap();
        let pulse_path = temp
            .path()
            .join("forge/.runtime/tasks/S0001-B001-T01/pulse.json");
        assert!(pulse_path.exists());
        TaskPulse::delete(temp.path(), "S0001-B001-T01").unwrap();
        assert!(!pulse_path.exists());
    }

    #[test]
    fn test_delete_nonexistent_is_ok() {
        let temp = tempdir().unwrap();
        let result = TaskPulse::delete(temp.path(), "S0001-B001-T99");
        assert!(result.is_ok());
    }

    #[test]
    fn test_write_patch_rfc6902() {
        let temp = tempdir().unwrap();
        let pulse = TaskPulse {
            context: Some(PulseContext {
                current_phase: "IMPLEMENTATION".to_string(),
                failure_count: 1,
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(temp.path(), "S0001-B001-T01").unwrap();

        let patch = serde_json::json!([
            { "op": "replace", "path": "/context/failure_count", "value": 3 }
        ]);
        TaskPulse::write_patch(temp.path(), "S0001-B001-T01", patch).unwrap();

        let updated = TaskPulse::read(temp.path(), "S0001-B001-T01").unwrap();
        assert_eq!(updated.context.unwrap().failure_count, 3);
    }

    #[test]
    fn test_patch_merges_context_phase() {
        let mut base = TaskPulse {
            context: Some(PulseContext {
                current_phase: "PLANNING".to_string(),
                failure_count: 0,
                rework_count: 0,
                ..Default::default()
            }),
            ..Default::default()
        };
        let other = TaskPulse {
            context: Some(PulseContext {
                current_phase: "IMPLEMENTATION".to_string(),
                failure_count: 1,
                rework_count: 1,
                ..Default::default()
            }),
            ..Default::default()
        };
        base.patch(other);
        let ctx = base.context.unwrap();
        assert_eq!(ctx.current_phase, "IMPLEMENTATION");
        assert_eq!(ctx.failure_count, 1);
        assert_eq!(ctx.rework_count, 1);
    }

    #[test]
    fn test_patch_deduplicates_findings() {
        let f = make_finding("AUDITOR", "FAIL", "coverage low");
        let mut base = TaskPulse {
            findings: vec![f.clone()],
            ..Default::default()
        };
        let other = TaskPulse {
            findings: vec![f.clone()],
            ..Default::default()
        };
        base.patch(other);
        assert_eq!(base.findings.len(), 1);
    }

    #[test]
    fn test_patch_deduplicates_memory() {
        let l = make_lesson("SMITH", "insight text", "technical");
        let mut base = TaskPulse {
            memory: vec![l.clone()],
            ..Default::default()
        };
        let other = TaskPulse {
            memory: vec![l.clone()],
            ..Default::default()
        };
        base.patch(other);
        assert_eq!(base.memory.len(), 1);
    }

    #[test]
    fn test_patch_deduplicates_checkpoints() {
        let cp = make_checkpoint("RED", "wrote failing test");
        let mut base = TaskPulse {
            checkpoints: vec![cp.clone()],
            ..Default::default()
        };
        let other = TaskPulse {
            checkpoints: vec![cp.clone()],
            ..Default::default()
        };
        base.patch(other);
        assert_eq!(base.checkpoints.len(), 1);
    }

    #[test]
    fn test_patch_merges_new_findings() {
        let f1 = make_finding("INSPECTOR", "PASS", "logic ok");
        let f2 = make_finding("AUDITOR", "FAIL", "coverage low");
        let mut base = TaskPulse {
            findings: vec![f1.clone()],
            ..Default::default()
        };
        let other = TaskPulse {
            findings: vec![f2.clone()],
            ..Default::default()
        };
        base.patch(other);
        assert_eq!(base.findings.len(), 2);
    }

    #[test]
    fn test_patch_merges_completed_steps_dedup() {
        let mut base = TaskPulse {
            context: Some(PulseContext {
                completed_steps: vec!["step1".to_string(), "step2".to_string()],
                ..Default::default()
            }),
            ..Default::default()
        };
        let other = TaskPulse {
            context: Some(PulseContext {
                completed_steps: vec!["step2".to_string(), "step3".to_string()],
                ..Default::default()
            }),
            ..Default::default()
        };
        base.patch(other);
        let steps = base.context.unwrap().completed_steps;
        assert_eq!(steps.len(), 3);
        assert!(steps.contains(&"step1".to_string()));
        assert!(steps.contains(&"step2".to_string()));
        assert!(steps.contains(&"step3".to_string()));
    }

    #[test]
    fn test_patch_updates_review() {
        let mut base = TaskPulse::default();
        let review = ReviewPackage {
            summary: "All good".to_string(),
            verdict: "PASS".to_string(),
            ..Default::default()
        };
        let other = TaskPulse {
            review: Some(review.clone()),
            ..Default::default()
        };
        base.patch(other);
        assert_eq!(base.review.unwrap().verdict, "PASS");
    }

    #[test]
    fn test_patch_updates_lease() {
        let mut base = TaskPulse::default();
        let lease = Lease {
            agent: "FOREMAN".to_string(),
            expires_at_secs: 9999,
        };
        let other = TaskPulse {
            lease: Some(lease),
            ..Default::default()
        };
        base.patch(other);
        assert_eq!(base.lease.unwrap().agent, "FOREMAN");
    }

    #[test]
    fn test_patch_no_context_preserves_base() {
        let mut base = TaskPulse {
            context: Some(PulseContext {
                current_phase: "REVIEW".to_string(),
                failure_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        };
        let other = TaskPulse::default(); // no context
        base.patch(other);
        let ctx = base.context.unwrap();
        assert_eq!(ctx.current_phase, "REVIEW");
        assert_eq!(ctx.failure_count, 2);
    }
}
