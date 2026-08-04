use crate::pure::task_machine::TaskStatus;
use crate::registry::pulse::ErrorContext;
use crate::transaction::AtomicTransaction;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct DependencyAnalysis {
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub blocks: Vec<String>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ImplementationState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub untracked_modified_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_diff: Option<String>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct VerificationCheck {
    #[serde(default)]
    pub logic_consistent: bool,
    #[serde(default)]
    pub ears_satisfiable: bool,
    #[serde(default)]
    pub infrastructure_blockers: bool,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Crisis {
    #[serde(default = "crate::pure::migration::default_schema_version")]
    pub schema_version: u32,
    pub gid: String,
    pub status: TaskStatus,
    pub failure_count: u32,
    pub title: String,
    pub dependency_analysis: DependencyAnalysis,
    pub error_history: Vec<ErrorContext>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation_state: Option<ImplementationState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_check: Option<VerificationCheck>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for Crisis {
    fn default() -> Self {
        Self {
            schema_version: crate::pure::migration::CURRENT_SCHEMA_VERSION,
            gid: String::new(),
            status: TaskStatus::Pending,
            failure_count: 0,
            title: String::new(),
            dependency_analysis: DependencyAnalysis::default(),
            error_history: Vec::new(),
            implementation_state: None,
            verification_check: None,
            extra: std::collections::BTreeMap::new(),
        }
    }
}

impl crate::transaction::RegistryData for Crisis {}

pub fn read_crisis(project_root: &Path, gid: &str) -> Result<Crisis> {
    let task_dir = project_root.join("forge/_runtime/tasks").join(gid);
    let json_path = task_dir.join("crisis.json");

    if !json_path.exists() {
        return Ok(Crisis {
            gid: gid.to_string(),
            ..Default::default()
        });
    }

    let content = std::fs::read_to_string(&json_path)?;
    let value: serde_json::Value = serde_json::from_str(&content)?;

    let engine = crate::pure::migration::get_migration_engine();
    let initial_version = engine.get_version(&value);
    let migrated_value = engine.migrate(value)?;
    let final_version = engine.get_version(&migrated_value);

    if final_version > initial_version {
        let _ = crate::registry::TaskPulse::append_finding(
            project_root,
            gid,
            crate::registry::pulse::FindingLogEntry {
                timestamp_secs: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
                schema_version: final_version,
                agent: "SYSTEM".to_string(),
                entry_type: crate::registry::pulse::FindingType::StateChange,
                finding_class: None,
                verdict: None,
                details: format!(
                    "Migrated crisis.json from V{} to V{}",
                    initial_version, final_version
                ),
                data: None,
                extra: std::collections::BTreeMap::new(),
            },
        );
    }

    Ok(serde_json::from_value(migrated_value)?)
}

pub fn write_crisis(project_root: &Path, crisis: &Crisis) -> Result<()> {
    let task_dir = project_root.join("forge/_runtime/tasks").join(&crisis.gid);
    std::fs::create_dir_all(&task_dir)?;

    let json_path = task_dir.join("crisis.json");

    let tx = AtomicTransaction::new(&json_path);

    tx.execute(|c: &mut Crisis| {
        *c = crisis.clone();
        Ok(())
    })
}

pub fn patch_crisis(project_root: &Path, gid: &str, patch: serde_json::Value) -> Result<()> {
    let task_dir = project_root.join("forge/_runtime/tasks").join(gid);
    std::fs::create_dir_all(&task_dir)?;

    let json_path = task_dir.join("crisis.json");

    let tx = AtomicTransaction::new(&json_path);

    tx.execute_patch::<Crisis>(patch)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_managing_crisis_records {
        use super::*;

        #[test]
        fn should_deserialize_crisis_with_lax_validation_preserving_unknown_fields() {
            let json = serde_json::json!({
                "gid": "S0001-B001-T01",
                "status": "STUCK",
                "failure_count": 3,
                "title": "Test Task",
                "dependency_analysis": {
                    "depends_on": [],
                    "blocks": [],
                    "unknown_dep_field": true
                },
                "error_history": [],
                "unknown_root_field": "val"
            });

            let crisis: Crisis = serde_json::from_value(json).unwrap();

            assert_eq!(crisis.extra.get("unknown_root_field").unwrap(), "val");
            assert_eq!(
                crisis
                    .dependency_analysis
                    .extra
                    .get("unknown_dep_field")
                    .unwrap(),
                true
            );

            let roundtrip = serde_json::to_value(&crisis).unwrap();
            assert_eq!(roundtrip["unknown_root_field"], "val");
            assert_eq!(roundtrip["dependency_analysis"]["unknown_dep_field"], true);
        }
    }
}
