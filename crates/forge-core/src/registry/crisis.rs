use crate::pure::task_machine::TaskStatus;
use crate::registry::pulse::ErrorContext;
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct DependencyAnalysis {
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ImplementationState {
    pub untracked_modified_files: Vec<String>,
    pub last_diff: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct VerificationCheck {
    pub logic_consistent: bool,
    pub ears_satisfiable: bool,
    pub infrastructure_blockers: bool,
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
}

pub fn read_crisis(project_root: &Path, global_id: &str) -> Result<Crisis> {
    let crisis_dir = project_root.join("forge/.runtime/pulses");
    let json_path = crisis_dir.join(format!("{}-crisis.json", global_id));

    if !json_path.exists() {
        return Ok(Crisis {
            global_id: global_id.to_string(),
            ..Crisis::default()
        });
    }

    read_registry(&json_path)
}

pub fn write_crisis(project_root: &Path, crisis: &Crisis) -> Result<()> {
    let crisis_dir = project_root.join("forge/.runtime/pulses");
    std::fs::create_dir_all(&crisis_dir)?;

    let json_path = crisis_dir.join(format!("{}-crisis.json", crisis.global_id));

    let tx = AtomicTransaction::new(&json_path);

    tx.execute(|c: &mut Crisis| {
        *c = crisis.clone();
        Ok(())
    })
}

pub fn patch_crisis(
    project_root: &Path,
    global_id: &str,
    patch: HashMap<String, serde_json::Value>,
) -> Result<()> {
    let crisis_dir = project_root.join("forge/.runtime/pulses");
    std::fs::create_dir_all(&crisis_dir)?;

    let json_path = crisis_dir.join(format!("{}-crisis.json", global_id));

    let tx = AtomicTransaction::new(&json_path);

    tx.execute_patch(patch)
}
