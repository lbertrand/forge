use crate::pure::graph_solver::StatusEngine;
use crate::pure::task_machine::{
    BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus, VisionStatus,
};
use crate::registry::task::get_task_status;
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct TaskEntry {
    pub id: String,
    pub title: String,
    
    /// Computed at runtime from pulse state. Not persisted in manifest (eventually).
    #[serde(default)]
    pub status: TaskStatus,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct BlueprintEntry {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<BlueprintStatus>,
    #[serde(default)]
    pub tasks: Vec<TaskEntry>,

    /// Computed at runtime from constituent tasks. Not persisted in manifest.
    #[serde(skip)]
    pub computed_status: BlueprintStatus,
}

impl BlueprintEntry {
    pub fn compute_status(&self) -> BlueprintStatus {
        // DRAFT and PROPOSED are hard administrative locks
        if let Some(status) = self.status
            && (status == BlueprintStatus::Draft || status == BlueprintStatus::Proposed)
        {
            return status;
        }

        if self.tasks.is_empty() {
            return self.status.unwrap_or(BlueprintStatus::Draft);
        }

        let task_statuses: Vec<TaskStatus> = self.tasks.iter().map(|t| t.status).collect();
        StatusEngine::compute_blueprint_status(&task_statuses, self.status)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct SpecificationEntry {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<SpecificationStatus>,
    #[serde(default)]
    pub blueprints: Vec<BlueprintEntry>,

    /// Computed at runtime from constituent blueprints. Not persisted in manifest.
    #[serde(skip)]
    pub computed_status: SpecificationStatus,
}

impl SpecificationEntry {
    pub fn compute_status(&self) -> SpecificationStatus {
        // DRAFT and PROPOSED are hard administrative locks
        if let Some(status) = self.status
            && (status == SpecificationStatus::Draft || status == SpecificationStatus::Proposed)
        {
            return status;
        }

        if self.blueprints.is_empty() {
            return self.status.unwrap_or(SpecificationStatus::Draft);
        }

        let mut min_status = SpecificationStatus::Deprecated;
        for bp in &self.blueprints {
            let status = bp.compute_status();
            if status.rank() <= min_status.rank() {
                min_status = match status {
                    BlueprintStatus::Draft => SpecificationStatus::Draft,
                    BlueprintStatus::Proposed => SpecificationStatus::Proposed,
                    BlueprintStatus::Approved => SpecificationStatus::Approved,
                    BlueprintStatus::Implementation => SpecificationStatus::Implementation,
                    BlueprintStatus::Verified => SpecificationStatus::Verified,
                    BlueprintStatus::Deprecated => SpecificationStatus::Deprecated,
                };
            }
        }

        min_status
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct StackDependency {
    pub name: String,
    pub cmd: String,
    pub args: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct TechnologyStack {
    pub name: String,
    pub dependencies: Vec<StackDependency>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct RetentionPolicy {
    pub archive_retention_days: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct PurityConfig {
    pub pure_directories: Vec<String>,
    pub forbidden_patterns: Vec<String>,
    pub extensions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GateDefinition {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_line_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<StackDependency>,
}

impl PartialEq for GateDefinition {
    fn eq(&self, other: &Self) -> bool {
        self.command == other.command
            && self.dependencies == other.dependencies
            && self.summary_line_pattern == other.summary_line_pattern
            && match (self.threshold, other.threshold) {
                (Some(a), Some(b)) => (a - b).abs() < f64::EPSILON || (a / b - 1.0).abs() < 1e-10,
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct ModularityConfig {
    #[serde(default = "default_max_lines")]
    pub max_file_lines: usize,
}

impl Default for ModularityConfig {
    fn default() -> Self {
        Self {
            max_file_lines: default_max_lines(),
        }
    }
}

fn default_max_lines() -> usize {
    500
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct FacilityConfig {
    #[serde(default)]
    pub gates: std::collections::BTreeMap<String, GateDefinition>,
    #[serde(default)]
    pub modularity: ModularityConfig,
    #[serde(default)]
    pub stack: Option<TechnologyStack>,
    #[serde(default)]
    pub retention: Option<RetentionPolicy>,
    #[serde(default)]
    pub purity: Option<PurityConfig>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct VisionEntry {
    pub status: VisionStatus,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Manifest {
    pub project: String,
    pub version: String,
    #[serde(default)]
    pub vision: VisionEntry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production_schedule: Option<Vec<String>>,
    #[serde(default)]
    pub config: FacilityConfig,
    pub specifications: Vec<SpecificationEntry>,
}

impl Manifest {
    pub fn compute_status(&self) -> ProjectPhase {
        let mut statuses = Vec::new();
        for spec in &self.specifications {
            statuses.push(spec.compute_status());
        }

        StatusEngine::compute_project_phase(&statuses)
    }

    pub fn populate_computed_statuses(&mut self, project_root: &Path) {
        for spec in &mut self.specifications {
            for bp in &mut spec.blueprints {
                for task_entry in &mut bp.tasks {
                    let global_id = format!("{}-{}-{}", spec.id, bp.id, task_entry.id);
                    let task_path = project_root
                        .join("forge/registry/specifications")
                        .join(&spec.id)
                        .join("blueprints")
                        .join(&bp.id)
                        .join("tasks")
                        .join(format!("{}.json", task_entry.id));
                    
                    task_entry.status = get_task_status(&task_path, &global_id);
                }
                bp.computed_status = bp.compute_status();
            }
            spec.computed_status = spec.compute_status();
        }
    }
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    let mut manifest: Manifest = read_registry(path)?;
    
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        manifest.populate_computed_statuses(&root);
    }
    
    Ok(manifest)
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tx = AtomicTransaction::new(path);

    tx.execute(|m: &mut Manifest| {
        *m = manifest.clone();
        Ok(())
    })
}

pub fn patch_manifest(path: &Path, patch: serde_json::Value) -> Result<()> {
    // Restriction: only config.* and production_schedule (S0012 2.1, B001 2.1)
    let restricted_msg = "ACCESS_DENIED: patch_manifest is restricted to config and production_schedule paths only.";
    if let Some(obj) = patch.as_object() {
        for key in obj.keys() {
            if key != "config" && key != "production_schedule" {
                return Err(anyhow::anyhow!(restricted_msg));
            }
        }
    } else if let Some(arr) = patch.as_array() {
        for op in arr {
            if let Some(path_str) = op["path"].as_str() {
                let is_config = path_str == "/config" || path_str.starts_with("/config/");
                let is_schedule = path_str == "/production_schedule" || path_str.starts_with("/production_schedule/");
                if !is_config && !is_schedule {
                    return Err(anyhow::anyhow!(restricted_msg));
                }
            }
        }
    }

    let tx = AtomicTransaction::new(path);

    tx.execute_patch(patch)
}
