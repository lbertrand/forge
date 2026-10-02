use crate::pure::graph_solver::{ResolverTask, StatusEngine};
use crate::pure::task_machine::{
    BlueprintStatus, ProjectPhase, SpecificationStatus, TaskStatus, VisionStatus,
};
use crate::registry::pulse::{FindingLogEntry, FindingType, TaskPulse};
use crate::registry::utils::read_registry_with_version;
use crate::transaction::AtomicTransaction;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct TaskEntry {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "is_pending")]
    pub status: TaskStatus,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<String>,

    /// Computed at runtime from pulse state. Not persisted in manifest.
    #[serde(skip_serializing, default)]
    pub computed_status: TaskStatus,

    /// Computed at runtime from pulse state. Not persisted in manifest.
    #[serde(skip_serializing, default)]
    pub computed_phase: crate::pure::task_machine::PulsePhase,

    /// Legacy field to prevent effective_status from being captured in 'extra' map and re-persisted
    #[serde(skip_serializing, default, rename = "effective_status")]
    pub _effective_status_ignore: serde_json::Value,

    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

fn is_pending(status: &TaskStatus) -> bool {
    *status == TaskStatus::Pending
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct BlueprintEntry {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub tasks: Vec<TaskEntry>,

    /// Computed at runtime from constituent tasks. Not persisted in manifest.
    #[serde(skip_serializing, default)]
    pub computed_status: BlueprintStatus,

    /// Legacy field to prevent status from being captured in 'extra' map and re-persisted (S0011-T13)
    #[serde(skip_serializing, default, rename = "status")]
    pub _status_ignore: serde_json::Value,

    /// Legacy field to prevent effective_status from being captured in 'extra' map and re-persisted
    #[serde(skip_serializing, default, rename = "effective_status")]
    pub _effective_status_ignore: serde_json::Value,

    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl BlueprintEntry {
    pub fn compute_status(&self) -> BlueprintStatus {
        if self.tasks.is_empty() {
            return BlueprintStatus::Draft;
        }

        let task_statuses: Vec<TaskStatus> = self.tasks.iter().map(|t| t.computed_status).collect();
        StatusEngine::compute_blueprint_status(&task_statuses, None)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct SpecificationEntry {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default)]
    pub blueprints: Vec<BlueprintEntry>,

    /// Computed at runtime from constituent blueprints. Not persisted in manifest.
    #[serde(skip_serializing, default)]
    pub computed_status: SpecificationStatus,

    /// Legacy field to prevent status from being captured in 'extra' map and re-persisted (S0011-T13)
    #[serde(skip_serializing, default, rename = "status")]
    pub _status_ignore: serde_json::Value,

    /// Legacy field to prevent effective_status from being captured in 'extra' map and re-persisted
    #[serde(skip_serializing, default, rename = "effective_status")]
    pub _effective_status_ignore: serde_json::Value,

    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl SpecificationEntry {
    pub fn compute_status(&self) -> SpecificationStatus {
        let blueprint_statuses: Vec<BlueprintStatus> = self
            .blueprints
            .iter()
            .map(BlueprintEntry::compute_status)
            .collect();
        StatusEngine::compute_specification_status(&blueprint_statuses, None)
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
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl PartialEq for GateDefinition {
    fn eq(&self, other: &Self) -> bool {
        self.command == other.command
            && self.dependencies == other.dependencies
            && self.summary_line_pattern == other.summary_line_pattern
            && self.extra == other.extra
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
    #[serde(default = "default_max_test_lines")]
    pub max_test_file_lines: usize,
    /// Path-component names that mark a file as test code, regardless of language
    /// (e.g. Rust/Python `tests`, JS `__tests__`, generic `spec`).
    #[serde(default = "default_test_directories")]
    pub test_directories: Vec<String>,
    /// Filename-stem markers that mark a file as test code across ecosystems
    /// (stem = filename with the final extension stripped). A marker ending in
    /// `_` is matched as a prefix (`stem.starts_with(marker)`, e.g. Python's
    /// `test_foo.py`); any other marker is matched as a suffix
    /// (`stem.ends_with(marker)`, e.g. `foo_test.go`, `foo.test.ts`, `FooTest.java`).
    #[serde(default = "default_test_filename_markers")]
    pub test_filename_markers: Vec<String>,
}

impl Default for ModularityConfig {
    fn default() -> Self {
        Self {
            max_file_lines: default_max_lines(),
            max_test_file_lines: default_max_test_lines(),
            test_directories: default_test_directories(),
            test_filename_markers: default_test_filename_markers(),
        }
    }
}

fn default_max_lines() -> usize {
    500
}

fn default_max_test_lines() -> usize {
    6000
}

pub fn default_test_directories() -> Vec<String> {
    vec![
        "tests".to_string(),
        "test".to_string(),
        "property_tests".to_string(),
        "__tests__".to_string(),
        "spec".to_string(),
        "specs".to_string(),
    ]
}

pub fn default_test_filename_markers() -> Vec<String> {
    vec![
        "test_".to_string(),
        "_test".to_string(),
        "_tests".to_string(),
        ".test".to_string(),
        ".spec".to_string(),
        "Test".to_string(),
        "Tests".to_string(),
        "Spec".to_string(),
    ]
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
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct VisionEntry {
    pub status: VisionStatus,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Manifest {
    pub project: String,
    pub version: String,
    #[serde(default = "crate::pure::migration::default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub vision: VisionEntry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production_schedule: Option<Vec<String>>,
    #[serde(default)]
    pub config: FacilityConfig,
    pub specifications: Vec<SpecificationEntry>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            project: String::new(),
            version: String::new(),
            schema_version: crate::pure::migration::CURRENT_SCHEMA_VERSION,
            vision: VisionEntry::default(),
            production_schedule: None,
            config: FacilityConfig::default(),
            specifications: Vec::new(),
            extra: std::collections::BTreeMap::new(),
        }
    }
}

impl crate::transaction::RegistryData for Manifest {}

impl Manifest {
    pub fn to_resolver_map(&self) -> std::collections::HashMap<String, ResolverTask> {
        let mut map = std::collections::HashMap::new();
        for spec in &self.specifications {
            for bp in &spec.blueprints {
                for task in &bp.tasks {
                    let global_id = format!("{}-{}-{}", spec.id, bp.id, task.id);
                    map.insert(
                        global_id,
                        ResolverTask {
                            id: task.id.clone(),
                            status: task.status,
                            depends_on: task.depends_on.clone(),
                            blocks: task.blocks.clone(),
                            specification: spec.id.clone(),
                            blueprint: bp.id.clone(),
                        },
                    );
                }
            }
        }
        map
    }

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
                    let pulse_dir = project_root.join("forge/_runtime/tasks").join(&global_id);

                    if !pulse_dir.exists() {
                        task_entry.computed_status = task_entry.status;
                        task_entry.computed_phase = crate::pure::task_machine::PulsePhase::Idle;
                        continue;
                    }

                    let pulse = TaskPulse::read(project_root, &global_id).ok();
                    let pulse_status = pulse
                        .as_ref()
                        .and_then(|p| p.context.as_ref())
                        .and_then(|ctx| ctx.status);
                    let pulse_phase = pulse
                        .as_ref()
                        .and_then(|p| p.context.as_ref())
                        .map(|ctx| ctx.phase)
                        .unwrap_or_default();

                    task_entry.computed_status = match pulse_status {
                        Some(ps) if ps != TaskStatus::Pending => ps,
                        _ => task_entry.status,
                    };

                    task_entry.computed_phase = pulse_phase;
                }
                bp.computed_status = bp.compute_status();
            }
            spec.computed_status = spec.compute_status();
        }
    }
}

pub fn read_manifest(path: &Path, global_id: Option<&str>) -> Result<Manifest> {
    read_manifest_ext(path, global_id, true)
}

pub fn read_manifest_ext(
    path: &Path,
    global_id: Option<&str>,
    populate_computed: bool,
) -> Result<Manifest> {
    let (mut manifest, initial_version, final_version): (Manifest, u32, u32) =
        read_registry_with_version(path)?;

    if final_version > initial_version {
        let gid_env = std::env::var("FORGE_GLOBAL_ID").ok();
        let effective_gid = global_id.or(gid_env.as_deref());

        if let Some(gid) = effective_gid
            && let Some(root) = WorkspaceManager::find_forge_root_from(path)
        {
            let _ = TaskPulse::append_finding(
                &root,
                gid,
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
                        "Migrated manifest.json from V{initial_version} to V{final_version}"
                    ),
                    data: None,
                    extra: std::collections::BTreeMap::new(),
                },
            );
        }
    }

    if populate_computed && let Some(root) = WorkspaceManager::find_forge_root_from(path) {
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

pub fn patch_manifest(
    path: &Path,
    patch: serde_json::Value,
    global_id: Option<&str>,
) -> Result<()> {
    // Restriction: config.*, production_schedule, and task statuses (S0012 2.1, B001 2.1)
    let restricted_msg = "ACCESS_DENIED: patch_manifest is restricted to config, production_schedule, and specifications paths only.";
    let status_restricted_msg = "RESTRICTED_PATH: patch_manifest is restricted from targeting blueprint or specification level status fields.";

    if let Some(obj) = patch.as_object() {
        for key in obj.keys() {
            if key == "specifications" {
                return Err(anyhow::anyhow!(status_restricted_msg));
            }
            if key != "config" && key != "production_schedule" {
                return Err(anyhow::anyhow!(restricted_msg));
            }
        }
    } else if let Some(arr) = patch.as_array() {
        for op in arr {
            if let Some(path_str) = op["path"].as_str() {
                // Block all status fields in manifest (S0012 2.1, T12)
                if path_str.contains("/status")
                    || path_str.contains("/effective_status")
                    || path_str.contains("/computed_status")
                    || path_str.contains("/computed_phase")
                {
                    return Err(anyhow::anyhow!(status_restricted_msg));
                }
                let is_config = path_str == "/config" || path_str.starts_with("/config/");
                let is_schedule = path_str == "/production_schedule"
                    || path_str.starts_with("/production_schedule/");
                let is_specs =
                    path_str == "/specifications" || path_str.starts_with("/specifications/");
                if !is_config && !is_schedule && !is_specs {
                    return Err(anyhow::anyhow!(restricted_msg));
                }
            }
        }
    }

    let tx = AtomicTransaction::new(path);

    tx.execute_patch::<Manifest>(patch)?;

    // Purge blueprint/spec status fields by round-tripping through Manifest struct (RE-16, S0012 2.4)
    // read_manifest will read from disk, and write_manifest will write it back
    // without the #[serde(skip)] fields. TaskEntry::status is NOT skipped and will be preserved.
    let manifest = read_manifest(path, global_id)?;
    write_manifest(path, &manifest)?;

    Ok(())
}

pub fn commit_manifest(path: &Path, global_id: &str, status: TaskStatus) -> Result<()> {
    let message = format!("merge({global_id}): transition to {status}");

    if let Some(repo_root) = WorkspaceManager::find_git_root_from(path) {
        let ws = WorkspaceManager::new(&repo_root);

        // Stage the manifest, plus the archived pulse.json when the sweep produced one.
        let archived_pulse = repo_root
            .join("forge/archives")
            .join(global_id)
            .join("pulse.json");

        let mut paths: Vec<&Path> = vec![path];
        if archived_pulse.exists() {
            paths.push(&archived_pulse);
        }

        // Best-effort, as before: a failure here must not abort the transition.
        let _ = ws.commit_paths(&paths, &message);
    }
    Ok(())
}
