use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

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
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct PulseContext {
    #[serde(default)]
    pub phase: crate::pure::task_machine::PulsePhase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::pure::task_machine::TaskStatus>,
    #[serde(default)]
    pub failure_count: u32,
    #[serde(default)]
    pub rework_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation_start_ts: Option<u64>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Lease {
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub expires_at_secs: u64,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct TaskPulse {
    #[serde(default = "crate::registry::migration::default_schema_version")]
    pub schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<PulseContext>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for TaskPulse {
    fn default() -> Self {
        Self {
            schema_version: crate::registry::migration::CURRENT_SCHEMA_VERSION,
            context: None,
            extra: std::collections::BTreeMap::new(),
        }
    }
}

impl crate::transaction::RegistryData for TaskPulse {}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FindingType {
    Verdict,
    Checkpoint,
    Lesson,
    StateChange,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct FindingLogEntry {
    #[serde(rename = "ts")]
    pub timestamp_secs: u64,
    #[serde(default = "crate::registry::migration::default_schema_version")]
    pub schema_version: u32,
    pub agent: String,
    #[serde(rename = "type")]
    pub entry_type: FindingType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<String>,
    pub details: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for FindingLogEntry {
    fn default() -> Self {
        Self {
            timestamp_secs: 0,
            schema_version: crate::registry::migration::CURRENT_SCHEMA_VERSION,
            agent: "UNKNOWN".to_string(),
            entry_type: FindingType::Checkpoint,
            verdict: None,
            details: String::new(),
            data: None,
            extra: std::collections::BTreeMap::new(),
        }
    }
}

impl TaskPulse {
    pub fn append_finding(
        project_root: &Path,
        global_id: &str,
        mut entry: FindingLogEntry,
    ) -> Result<()> {
        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
        std::fs::create_dir_all(&pulse_dir)?;

        // Ensure schema_version is set to current
        entry.schema_version = crate::registry::migration::CURRENT_SCHEMA_VERSION;

        // Truncate massive strings in details and data to prevent log bloat
        if entry.details.len() > 10_000 {
            entry.details = format!(
                "{} ... [TRUNCATED {} characters] ... {}",
                &entry.details[..500],
                entry.details.len() - 1000,
                &entry.details[entry.details.len() - 500..]
            );
        }

        if let Some(data) = entry.data {
            entry.data = Some(crate::pure::audit::truncate_json(data, 10_000));
        }

        let log_path = pulse_dir.join("findings.log");
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)?;

        let line = serde_json::to_string(&entry)? + "\n";
        use std::io::Write;
        file.write_all(line.as_bytes())?;
        Ok(())
    }
    pub fn read(project_root: &Path, global_id: &str) -> Result<Self> {
        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
        let archive_dir = project_root.join("forge/archives").join(global_id);

        let json_path = if pulse_dir.exists() {
            pulse_dir.join("pulse.json")
        } else {
            archive_dir.join("pulse.json")
        };

        if json_path.exists() {
            let content = std::fs::read_to_string(&json_path)?;
            if !content.trim().is_empty() {
                let value: serde_json::Value = serde_json::from_str(&content)?;

                // Apply migrations
                let engine = crate::registry::migration::get_migration_engine();
                let initial_version = engine.get_version(&value);
                let migrated_value = engine.migrate(value)?;
                let final_version = engine.get_version(&migrated_value);

                if final_version > initial_version && pulse_dir.exists() {
                    let _ = Self::append_finding(
                        project_root,
                        global_id,
                        FindingLogEntry {
                            timestamp_secs: std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs(),
                            schema_version: final_version,
                            agent: "SYSTEM".to_string(),
                            entry_type: FindingType::StateChange,
                            verdict: None,
                            details: format!(
                                "Migrated pulse.json from V{} to V{}",
                                initial_version, final_version
                            ),
                            data: None,
                            extra: std::collections::BTreeMap::new(),
                        },
                    );
                }

                let pulse = serde_json::from_value(migrated_value)?;
                return Ok(pulse);
            }
        }

        Ok(Self::default())
    }

    pub fn read_findings(project_root: &Path, global_id: &str) -> Result<Vec<FindingLogEntry>> {
        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
        let archive_dir = project_root.join("forge/archives").join(global_id);

        let log_path = if pulse_dir.exists() {
            pulse_dir.join("findings.log")
        } else {
            archive_dir.join("findings.log")
        };

        if !log_path.exists() {
            return Ok(vec![]);
        }

        let content = std::fs::read_to_string(log_path)?;
        let engine = crate::registry::migration::get_migration_engine();

        let mut entries = Vec::new();
        for line in content.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let value = serde_json::from_str::<serde_json::Value>(line)?;
            let migrated_value = engine.migrate(value)?;
            let entry = serde_json::from_value::<FindingLogEntry>(migrated_value)?;
            entries.push(entry);
        }
        Ok(entries)
    }

    pub fn write(&self, project_root: &Path, global_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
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
        role: Option<crate::pure::task_machine::AgentRole>,
    ) -> Result<()> {
        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
        std::fs::create_dir_all(&pulse_dir)?;

        let json_path = pulse_dir.join("pulse.json");

        // RE-12: Strictly block status and phase modifications in pulse patches.
        // Status changes MUST go through transition_task.
        // Phase changes MUST go through transition_phase.
        let is_restricted_mod = if let Some(obj) = patch.as_object() {
            obj.contains_key("status")
                || obj.contains_key("phase")
                || (obj
                    .get("context")
                    .and_then(|c| c.as_object())
                    .map(|c| c.contains_key("status") || c.contains_key("phase"))
                    .unwrap_or(false))
        } else if let Some(arr) = patch.as_array() {
            arr.iter().any(|op| {
                let path = op["path"].as_str().unwrap_or("");
                path == "/status"
                    || path == "/phase"
                    || path == "/context/status"
                    || path == "/context/phase"
                    || path.starts_with("/status/")
                    || path.starts_with("/phase/")
                    || path.starts_with("/context/status/")
                    || path.starts_with("/context/phase/")
                    || path == "/extra/status"
                    || path == "/extra/phase"
                    || path == "/context/extra/status"
                    || path == "/context/extra/phase"
            })
        } else {
            false
        };

        if is_restricted_mod
            && !matches!(
                role,
                Some(crate::pure::task_machine::AgentRole::Governor)
                    | Some(crate::pure::task_machine::AgentRole::Planner)
            )
        {
            return Err(anyhow::anyhow!(
                "ACCESS_DENIED: Role {:?} is not permitted to modify status or phase in patch_pulse. Use transition_task or transition_phase.",
                role
            ));
        }

        let tx = crate::transaction::AtomicTransaction::new(&json_path);
        tx.execute_patch::<TaskPulse>(patch)?;

        Ok(())
    }

    /// Transitions the pulse phase to a new value after validating with PulseMachine.
    pub fn transition_phase(
        project_root: &Path,
        global_id: &str,
        from_phase: crate::pure::task_machine::PulsePhase,
        to_phase: crate::pure::task_machine::PulsePhase,
        role: Option<crate::pure::task_machine::AgentRole>,
    ) -> Result<()> {
        use crate::pure::task_machine::PulseMachine;

        if !PulseMachine::is_phase_transition_legal(from_phase, to_phase, role) {
            eprintln!(
                "[DEBUG] transition_phase: ILLEGAL TRANSITION {} -> {} by {:?}",
                from_phase, to_phase, role
            );
            return Err(anyhow::anyhow!(
                "INVALID_PHASE_TRANSITION: {} -> {} by {:?}",
                from_phase,
                to_phase,
                role
            ));
        }

        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
        let json_path = pulse_dir.join("pulse.json");

        let tx = crate::transaction::AtomicTransaction::new(&json_path);
        tx.execute(|p: &mut TaskPulse| {
            let mut ctx = p.context.take().unwrap_or_default();
            if ctx.phase != from_phase {
                let actual = ctx.phase;
                p.context = Some(ctx);
                return Err(anyhow::anyhow!(
                    "PHASE_MISMATCH: current is {}, expected {}",
                    actual,
                    from_phase
                ));
            }
            ctx.phase = to_phase;
            if to_phase == crate::pure::task_machine::PulsePhase::Implementation {
                ctx.implementation_start_ts = Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs(),
                );
            }
            p.context = Some(ctx);
            Ok(())
        })?;

        Ok(())
    }

    /// Performs a deep merge of another pulse state into this one.
    pub fn patch(&mut self, other: TaskPulse) {
        let mut current_context = self.context.take().unwrap_or_default();
        if let Some(other_context) = other.context {
            // Protect status field
            if let Some(other_status) = other_context.status
                && (current_context.status.is_none()
                    || current_context.status == Some(other_status)
                    || !other_status.is_terminal())
            {
                current_context.status = Some(other_status);
            }

            current_context.phase = other_context.phase;

            current_context.failure_count = other_context.failure_count;
            current_context.rework_count = other_context.rework_count;

            // Merge extra fields in context
            for (k, v) in other_context.extra {
                current_context.extra.insert(k, v);
            }
        }
        self.context = Some(current_context);

        // Merge root extra fields
        for (k, v) in other.extra {
            self.extra.insert(k, v);
        }
    }

    pub fn delete(project_root: &Path, global_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/_runtime/tasks").join(global_id);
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

    #[test]
    fn test_pulse_lax_validation() {
        let json = serde_json::json!({
            "context": {
                "current_phase": "IMPLEMENTATION",
                "failure_count": 0,
                "unknown_field": "preserved"
            },
            "root_unknown": 123
        });

        let pulse: TaskPulse = serde_json::from_value(json).unwrap();

        // Verify unknown fields are in 'extra' maps
        assert_eq!(
            pulse.extra.get("root_unknown").unwrap(),
            &serde_json::json!(123)
        );
        assert_eq!(
            pulse
                .context
                .as_ref()
                .unwrap()
                .extra
                .get("unknown_field")
                .unwrap(),
            &serde_json::json!("preserved")
        );

        // Verify roundtrip preserves them
        let roundtrip = serde_json::to_value(&pulse).unwrap();
        assert_eq!(roundtrip["root_unknown"], 123);
        assert_eq!(roundtrip["context"]["unknown_field"], "preserved");
    }

    #[test]
    fn test_patch_pulse_status_lock() {
        let temp = tempdir().unwrap();
        let global_id = "S0001-B001-T01";

        let mut pulse = TaskPulse::default();
        let ctx = PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        };
        pulse.context = Some(ctx);

        pulse.write(temp.path(), global_id).unwrap();

        // Attempt to bypass state machine via patch_pulse
        let patch = serde_json::json!([
            { "op": "replace", "path": "/context/extra/status", "value": "COMPLETED" }
        ]);
        let res = TaskPulse::write_patch(temp.path(), global_id, patch, None);

        assert!(
            res.is_err(),
            "patch_pulse should reject status modifications"
        );
        assert!(res.unwrap_err().to_string().contains("ACCESS_DENIED"));
    }

    #[test]
    fn test_patch_pulse_status_protection_via_merge() {
        let mut base = TaskPulse::default();
        let ctx_base = PulseContext {
            status: Some(TaskStatus::InProgress),
            ..Default::default()
        };
        base.context = Some(ctx_base);

        let mut other = TaskPulse::default();
        let ctx_other = PulseContext {
            status: Some(TaskStatus::Completed),
            ..Default::default()
        };
        other.context = Some(ctx_other);

        base.patch(other);

        // Status should NOT have changed because terminal transitions are blocked in patch
        let status = base.context.unwrap().status.unwrap();
        assert_eq!(status, TaskStatus::InProgress);
    }

    #[test]
    fn test_read_findings_migration() {
        use tempfile::tempdir;
        let temp = tempdir().unwrap();
        let root = temp.path();
        let gid = "S1-B1-T1";
        let task_dir = root.join("forge/_runtime/tasks").join(gid);
        std::fs::create_dir_all(&task_dir).unwrap();

        // Write a legacy entry (no schema_version)
        let legacy_entry = serde_json::json!({
            "ts": 123456789,
            "agent": "SMITH",
            "type": "VERDICT",
            "verdict": "PASS",
            "details": "Legacy finding"
        });
        let log_path = task_dir.join("findings.log");
        std::fs::write(&log_path, format!("{}\n", legacy_entry)).unwrap();

        let findings = TaskPulse::read_findings(root, gid).unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].details, "Legacy finding");
        assert_eq!(
            findings[0].schema_version,
            crate::registry::migration::CURRENT_SCHEMA_VERSION
        );
    }
}
