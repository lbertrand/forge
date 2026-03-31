use crate::pure::graph_solver::StatusEngine;
use crate::pure::task_machine::{BlueprintStatus, ProjectPhase};
use crate::registry::blueprint::read_blueprint;
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct SpecificationEntry {
    pub id: String,
    pub title: String,
    pub file: String,
    pub blueprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<BlueprintStatus>,
}

impl SpecificationEntry {
    pub fn compute_status(&self, project_root: &Path) -> Result<BlueprintStatus> {
        // Validate file exists
        let spec_file = project_root.join(&self.file);
        if !spec_file.exists() {
            anyhow::bail!("Specification file not found: {:?}", spec_file);
        }

        if let Some(blueprint_id) = &self.blueprint {
            let blueprint_dir = project_root
                .join("forge/registry/blueprints")
                .join(blueprint_id);
            let blueprint_path_json = blueprint_dir.join("manifest.json");
            let blueprint_path_toon = blueprint_dir.join("manifest.toon");

            let actual_path = if blueprint_path_toon.exists() {
                Some(blueprint_path_toon)
            } else if blueprint_path_json.exists() {
                Some(blueprint_path_json)
            } else {
                None
            };

            if let Some(path) = actual_path {
                let blueprint = read_blueprint(&path)?;
                return blueprint.compute_status(&path);
            }
        }
        Ok(self.status.unwrap_or(BlueprintStatus::Draft))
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
pub struct Manifest {
    pub project: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production_schedule: Option<Vec<String>>,
    #[serde(default)]
    pub config: FacilityConfig,
    pub specifications: Vec<SpecificationEntry>,
}

impl Manifest {
    pub fn compute_status(&self, project_root: &Path) -> Result<ProjectPhase> {
        let mut statuses = Vec::new();
        for spec in &self.specifications {
            statuses.push(spec.compute_status(project_root)?);
        }

        Ok(StatusEngine::compute_project_phase(&statuses))
    }
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    read_registry(path)
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|m: &mut Manifest| {
        *m = manifest.clone();
        Ok(())
    })
}
