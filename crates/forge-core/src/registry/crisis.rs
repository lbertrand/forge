use crate::pure::task_machine::TaskStatus;
use crate::registry::pulse::ErrorContext;
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct DependencyAnalysis {
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ImplementationState {
    pub untracked_modified_files: Vec<String>,
    pub last_diff: Option<String>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct VerificationCheck {
    pub logic_consistent: bool,
    pub ears_satisfiable: bool,
    pub infrastructure_blockers: bool,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Crisis {
    pub global_id: String,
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

impl crate::transaction::RegistryData for Crisis {}

pub fn read_crisis(project_root: &Path, global_id: &str) -> Result<Crisis> {
    let task_dir = project_root.join("forge/_runtime/tasks").join(global_id);
    let json_path = task_dir.join("crisis.json");

    if !json_path.exists() {
        return Ok(Crisis {
            global_id: global_id.to_string(),
            ..Default::default()
        });
    }

    read_registry(&json_path)
}

pub fn write_crisis(project_root: &Path, crisis: &Crisis) -> Result<()> {
    let task_dir = project_root
        .join("forge/_runtime/tasks")
        .join(&crisis.global_id);
    std::fs::create_dir_all(&task_dir)?;

    let json_path = task_dir.join("crisis.json");

    let tx = AtomicTransaction::new(&json_path);

    tx.execute(|c: &mut Crisis| {
        *c = crisis.clone();
        Ok(())
    })
}

pub fn patch_crisis(project_root: &Path, global_id: &str, patch: serde_json::Value) -> Result<()> {
    let task_dir = project_root.join("forge/_runtime/tasks").join(global_id);
    std::fs::create_dir_all(&task_dir)?;

    let json_path = task_dir.join("crisis.json");

    let tx = AtomicTransaction::new(&json_path);

    tx.execute_patch::<Crisis>(patch)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crisis_lax_validation() {
        let json = serde_json::json!({
            "global_id": "S0001-B001-T01",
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
