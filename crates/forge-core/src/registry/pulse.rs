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
    #[serde(default = "crate::pure::migration::default_schema_version")]
    pub schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<PulseContext>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for TaskPulse {
    fn default() -> Self {
        Self {
            schema_version: crate::pure::migration::CURRENT_SCHEMA_VERSION,
            context: None,
            extra: std::collections::BTreeMap::new(),
        }
    }
}

impl crate::transaction::RegistryData for TaskPulse {}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FindingClass {
    PlanCorrectness,
    VerificationHardening,
}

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
    #[serde(default = "crate::pure::migration::default_schema_version")]
    pub schema_version: u32,
    pub agent: String,
    #[serde(rename = "type")]
    pub entry_type: FindingType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding_class: Option<FindingClass>,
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
            schema_version: crate::pure::migration::CURRENT_SCHEMA_VERSION,
            agent: "UNKNOWN".to_string(),
            entry_type: FindingType::Checkpoint,
            finding_class: None,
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
        entry.schema_version = crate::pure::migration::CURRENT_SCHEMA_VERSION;

        // Truncate massive strings in details and data to prevent log bloat
        entry.details = match crate::pure::audit::truncate_json(
            serde_json::Value::String(entry.details),
            10_000,
        ) {
            serde_json::Value::String(s) => s,
            _ => unreachable!("truncate_json preserves the String variant"),
        };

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
        let archive_dir = project_root.join("forge/_runtime/archives").join(global_id);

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
                let engine = crate::pure::migration::get_migration_engine();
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
                            finding_class: None,
                            verdict: None,
                            details: format!(
                                "Migrated pulse.json from V{initial_version} to V{final_version}"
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
        let archive_dir = project_root.join("forge/_runtime/archives").join(global_id);

        let log_path = if pulse_dir.exists() {
            pulse_dir.join("findings.log")
        } else {
            archive_dir.join("findings.log")
        };

        if !log_path.exists() {
            return Ok(vec![]);
        }

        let content = std::fs::read_to_string(log_path)?;
        let engine = crate::pure::migration::get_migration_engine();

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

        let patch = crate::pure::json_patch::normalize_patch(&patch);

        // RE-12: Strictly block status and phase modifications in pulse patches.
        // Status changes MUST go through transition_task.
        // Phase changes MUST go through transition_phase.
        let is_restricted_mod = if let Some(obj) = patch.as_object() {
            obj.contains_key("status")
                || obj.contains_key("phase")
                || obj
                    .get("context")
                    .and_then(|c| c.as_object())
                    .is_some_and(|c| c.contains_key("status") || c.contains_key("phase"))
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
                Some(
                    crate::pure::task_machine::AgentRole::Governor
                        | crate::pure::task_machine::AgentRole::Planner
                )
            )
        {
            return Err(anyhow::anyhow!(
                "ACCESS_DENIED: Role {role:?} is not permitted to modify status or phase in patch_pulse. Use transition_task or transition_phase."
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
                "[DEBUG] transition_phase: ILLEGAL TRANSITION {from_phase} -> {to_phase} by {role:?}"
            );
            return Err(anyhow::anyhow!(
                "INVALID_PHASE_TRANSITION: {from_phase} -> {to_phase} by {role:?}"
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
                    "PHASE_MISMATCH: current is {actual}, expected {from_phase}"
                ));
            }

            // Phase / Status compatibility check (RE-64: Governor bypasses)
            if !matches!(role, Some(crate::pure::task_machine::AgentRole::Governor))
                && let Some(status) = ctx.status
                && !to_phase.is_compatible_with_status(status)
            {
                p.context = Some(ctx);
                return Err(anyhow::anyhow!(
                    "STATUS_PHASE_CONFLICT: Phase {to_phase} is not permitted while task is in status {status}"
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
