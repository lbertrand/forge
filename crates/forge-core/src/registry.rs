use crate::pure::graph_solver::StatusEngine;
pub use crate::pure::task_machine::{AgentRole, BlueprintStatus, ProjectPhase, TaskStatus};
use crate::transaction::{AtomicTransaction, get_thread_lock};
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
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
        if let Some(blueprint_id) = &self.blueprint {
            let blueprint_path = project_root
                .join("forge/registry/blueprints")
                .join(blueprint_id)
                .join("manifest.json");
            if blueprint_path.exists() {
                let blueprint = read_blueprint(&blueprint_path)?;
                return blueprint.compute_status(&blueprint_path);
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

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct FacilityConfig {
    #[serde(default)]
    pub gates: std::collections::BTreeMap<String, String>,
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
    #[serde(default)]
    pub config: FacilityConfig,
    #[serde(default)]
    pub status: ProjectPhase,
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

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Blueprint {
    pub id: String,
    pub title: String,
    pub specification: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<BlueprintStatus>,
    #[serde(default, skip_serializing)]
    pub tasks: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ReviewPackage {
    pub summary: String,
    pub traceability: std::collections::BTreeMap<String, String>,
    pub quality_gates: std::collections::BTreeMap<String, String>,
    pub verdict: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Finding {
    pub agent: String,
    pub timestamp_secs: u64,
    pub verdict: String,
    pub details: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Lesson {
    pub agent: String,
    pub timestamp_secs: u64,
    pub insight: String,
    pub category: String, // e.g., "technical", "procedural", "environment"
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Checkpoint {
    pub timestamp_secs: u64,
    pub phase: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct ErrorContext {
    pub agent: String,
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
    pub agent: String,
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
}

impl TaskPulse {
    pub fn read(project_root: &Path, task_id: &str) -> Result<Self> {
        let path = project_root
            .join("forge/.runtime/pulses")
            .join(format!("{}.json", task_id));
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path)?;
        let pulse = serde_json::from_str(&content)?;
        Ok(pulse)
    }

    pub fn write(&self, project_root: &Path, task_id: &str) -> Result<()> {
        let pulse_dir = project_root.join("forge/.runtime/pulses");
        std::fs::create_dir_all(&pulse_dir)?;
        let path = pulse_dir.join(format!("{}.json", task_id));
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn delete(project_root: &Path, task_id: &str) -> Result<()> {
        let path = project_root
            .join("forge/.runtime/pulses")
            .join(format!("{}.json", task_id));
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Task {
    pub id: String,
    pub blueprint: String,
    pub title: String,
    pub status: TaskStatus,
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
    pub ears_requirements: Vec<String>,
    #[serde(default)]
    pub bdd_scenarios: Vec<String>,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<ReviewPackage>,
}

impl Task {
    /// Checks if the task is currently leased and the lease has not expired.
    pub fn is_leased(&self, pulse: &TaskPulse) -> bool {
        if let Some(lease) = &pulse.lease {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            return lease.expires_at_secs > now;
        }
        false
    }

    /// Attempts to lease the task for a specific agent.
    /// Returns true if the lease was acquired or renewed.
    pub fn lease_task(&mut self, pulse: &mut TaskPulse, agent: &str, duration_secs: u64) -> bool {
        if self.is_leased(pulse) && pulse.lease.as_ref().is_some_and(|l| l.agent != agent) {
            return false;
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        pulse.lease = Some(Lease {
            agent: agent.to_string(),
            expires_at_secs: now + duration_secs,
        });
        true
    }

    /// Explicitly releases a lease.
    pub fn release_lease(&mut self, pulse: &mut TaskPulse) {
        pulse.lease = None;
    }
}

impl Blueprint {
    pub fn compute_status(&self, path: &Path) -> Result<BlueprintStatus> {
        let manual = self.status.unwrap_or(BlueprintStatus::Draft);

        // DRAFT and PROPOSED are hard administrative locks
        if manual == BlueprintStatus::Draft || manual == BlueprintStatus::Proposed {
            return Ok(manual);
        }

        let mut task_statuses = Vec::new();
        if let Some(parent) = path.parent() {
            let tasks_dir = parent.join("tasks");
            if tasks_dir.is_dir() {
                for entry in std::fs::read_dir(tasks_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                        if let Ok(task) = read_json::<Task>(&path) {
                            task_statuses.push(task.status);
                        } else {
                            task_statuses.push(TaskStatus::Stuck);
                        }
                    }
                }
            }
        }

        Ok(StatusEngine::compute_blueprint_status(
            &task_statuses,
            self.status,
        ))
    }
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    read_json(path)
}

pub fn read_blueprint(path: &Path) -> Result<Blueprint> {
    let mut blueprint: Blueprint = read_json(path)?;

    // Dynamically discover tasks
    if let Some(parent) = path.parent() {
        let tasks_dir = parent.join("tasks");
        if tasks_dir.is_dir() {
            let mut tasks = Vec::new();
            for entry in std::fs::read_dir(tasks_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file()
                    && path.extension().and_then(|s| s.to_str()) == Some("json")
                    && let Some(file_stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    tasks.push(file_stem.to_string());
                }
            }
            tasks.sort();
            blueprint.tasks = tasks;
        }
    }

    Ok(blueprint)
}

pub fn read_task(path: &Path) -> Result<Task> {
    read_json(path)
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|m: &mut Manifest| {
        *m = manifest.clone();
        Ok(())
    })
}

pub fn write_blueprint(path: &Path, blueprint: &Blueprint) -> Result<()> {
    let tx = AtomicTransaction::new(path);
    tx.execute(|b: &mut Blueprint| {
        *b = blueprint.clone();
        Ok(())
    })
}

pub fn write_task(path: &Path, task: &Task) -> Result<()> {
    let old_task: Option<Task> = read_task(path).ok();

    let tx = AtomicTransaction::new(path);
    tx.execute(|t: &mut Task| {
        *t = task.clone();
        Ok(())
    })?;

    if let Some(old) = old_task
        && old.status != task.status
    {
        let message = format!("docs({}): promote to {}", task.id, task.status);
        // Attempt to commit
        if let Some(repo_root) = WorkspaceManager::find_git_root_from(path) {
            let ws = WorkspaceManager::new(&repo_root);
            // We ignore errors here as per requirement: "gracefully skip commits... or when no changes are detected"
            let _ = ws.commit_file(path, &message);
        }
    }

    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let lock = get_thread_lock(path);
    let _guard = lock.lock().unwrap();

    let file = std::fs::File::open(path)?;
    file.lock_shared()?;

    let content = std::fs::read_to_string(path)?;
    let value = serde_json::from_str(&content)?;

    let _ = file.unlock();
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use tempfile::{NamedTempFile, tempdir};

    #[test]
    fn test_task_pulse_context_failure_count() {
        let pulse = TaskPulse {
            context: Some(PulseContext {
                failure_count: 3,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(pulse.context.unwrap().failure_count, 3);
    }

    #[test]
    fn test_blueprint_serialization_includes_status() {
        let file = NamedTempFile::new().unwrap();
        let blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            status: Some(BlueprintStatus::Approved),
            tasks: vec!["B0001-T01".to_string()],
        };

        write_blueprint(file.path(), &blueprint).unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        assert!(content.contains("\"status\""));
        assert!(!content.contains("\"tasks\""));
    }

    #[test]
    fn test_dynamic_task_discovery() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let manifest_path = blueprint_dir.join("manifest.json");
        let manifest_content = r#"{
            "id": "B0001",
            "title": "Test Blueprint",
            "specification": "S0001"
        }"#;
        std::fs::write(&manifest_path, manifest_content).unwrap();

        std::fs::write(tasks_dir.join("B0001-T01.json"), "{}").unwrap();
        std::fs::write(tasks_dir.join("B0001-T02.json"), "{}").unwrap();
        std::fs::write(tasks_dir.join("not-a-task.txt"), "{}").unwrap();

        let blueprint = read_blueprint(&manifest_path).unwrap();

        assert!(blueprint.tasks.contains(&"B0001-T01".to_string()));
        assert!(blueprint.tasks.contains(&"B0001-T02".to_string()));
        assert_eq!(blueprint.tasks.len(), 2);
    }

    #[test]
    fn test_blueprint_status_computation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            status: Some(BlueprintStatus::Approved),
            ..Default::default()
        };

        // All tasks PENDING -> PENDING
        let t1 = Task {
            id: "T1".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join("T1.json"),
            serde_json::to_string(&t1).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tasks_dir.join("T2.json"),
            serde_json::to_string(&t2).unwrap(),
        )
        .unwrap();

        let manifest_path = blueprint_dir.join("manifest.json");
        assert_eq!(
            blueprint.compute_status(&manifest_path).unwrap(),
            BlueprintStatus::Approved
        );

        // Some COMPLETED -> IN_PROGRESS
        let t1_done = Task {
            id: "T1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join("T1.json"),
            serde_json::to_string(&t1_done).unwrap(),
        )
        .unwrap();
        assert_eq!(
            blueprint.compute_status(&manifest_path).unwrap(),
            BlueprintStatus::Implementation
        );

        // All COMPLETED -> COMPLETED
        let t2_done = Task {
            id: "T2".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join("T2.json"),
            serde_json::to_string(&t2_done).unwrap(),
        )
        .unwrap();
        assert_eq!(
            blueprint.compute_status(&manifest_path).unwrap(),
            BlueprintStatus::Verified
        );
    }

    #[test]
    fn test_manifest_status_computation() {
        let sandbox = crate::sandbox::Sandbox::new();
        let project_root = sandbox.path();

        let blueprint_id = "B0001";
        let blueprint_dir = project_root
            .join("forge/registry/blueprints")
            .join(blueprint_id);
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let blueprint_manifest_path = blueprint_dir.join("manifest.json");
        let blueprint_json = serde_json::json!({
            "id": blueprint_id,
            "title": "Test",
            "specification": "S0001",
            "status": "APPROVED"
        });
        std::fs::write(&blueprint_manifest_path, blueprint_json.to_string()).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join("T1.json"),
            serde_json::to_string(&t1).unwrap(),
        )
        .unwrap();

        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Test Spec".to_string(),
                file: "forge/specifications/S0001.md".to_string(),
                blueprint: Some(blueprint_id.to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };

        assert_eq!(
            manifest.compute_status(project_root.as_path()).unwrap(),
            ProjectPhase::Review
        );

        // Add a pending spec
        let mut manifest2 = manifest.clone();
        manifest2.specifications.push(SpecificationEntry {
            id: "S0002".to_string(),
            title: "DRAFT Spec".to_string(),
            file: "S0002.md".to_string(),
            blueprint: None,
            ..Default::default()
        });

        assert_eq!(
            manifest2.compute_status(project_root.as_path()).unwrap(),
            ProjectPhase::Implementation
        );
    }

    #[test]
    fn test_read_manifest_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "project": "Forge",
            "version": "0.1.0",
            "specifications": [
                {
                    "id": "S0001",
                    "title": "Test Spec",
                    "file": "forge/specifications/S0001.md",
                    "blueprint": "B0001"
                }
            ]
        }"#;
        file.write_all(content.as_bytes()).unwrap();

        let manifest = read_manifest(file.path()).unwrap();
        assert_eq!(manifest.project, "Forge");
        assert_eq!(manifest.specifications.len(), 1);
        assert_eq!(manifest.specifications[0].id, "S0001");
    }

    #[test]
    fn test_read_task_success() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{
            "id": "B0001-T01",
            "blueprint": "B0001",
            "title": "Test Task",
            "status": "PENDING",
            "depends_on": [],
            "blocks": ["B0001-T02"],
            "ears_requirements": ["The system shall work."]
        }"#;
        file.write_all(content.as_bytes()).unwrap();

        let task = read_task(file.path()).unwrap();
        assert_eq!(task.id, "B0001-T01");
        assert_eq!(task.blueprint, "B0001");
        assert_eq!(task.status, TaskStatus::Pending);
        assert_eq!(task.blocks, vec!["B0001-T02"]);
    }

    #[test]
    fn test_read_manifest_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "project": "Forge", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_manifest(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_task_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "id": "B0001-T01", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_task(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_write_manifest_success() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![SpecificationEntry {
                id: "S0001".to_string(),
                title: "Test Spec".to_string(),
                file: "forge/specifications/S0001.md".to_string(),
                blueprint: Some("B0001".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };

        write_manifest(file.path(), &manifest).unwrap();

        let read_back = read_manifest(file.path()).unwrap();
        assert_eq!(manifest, read_back);
    }

    #[test]
    fn test_read_manifest_not_found() {
        let path = Path::new("completely_missing_manifest.json");
        let result = read_manifest(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_manifest_fail() {
        let path = Path::new("/non_existent_dir/manifest.json");
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            ..Default::default()
        };
        let result = write_manifest(path, &manifest);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_task_commit_fail() {
        let _guard = crate::test_utils::SERIAL_TEST.lock().unwrap();
        let temp = tempdir().unwrap();
        let repo_dir = temp.path().join("repo");
        std::fs::create_dir(&repo_dir).unwrap();

        // Create .git directory to make it look like a repo but without actually initializing it properly
        // so that git commands fail.
        std::fs::create_dir(repo_dir.join(".git")).unwrap();

        let task_path = repo_dir.join("task.json");
        let task = Task {
            id: "T1".to_string(),
            ..Default::default()
        };

        // write_task should still return Ok(()) even if commit fails (graceful degradation)
        write_task(&task_path, &task).unwrap();
    }

    #[test]
    fn test_write_task_no_git() {
        let temp = tempfile::tempdir().unwrap();
        let task_path = temp.path().join("task.json");
        let task = Task {
            id: "T1".to_string(),
            ..Default::default()
        };
        // Should succeed even if not a git repo
        write_task(&task_path, &task).unwrap();
        assert!(task_path.exists());
    }

    #[test]
    fn test_write_task_success() {
        let file = NamedTempFile::new().unwrap();
        let task = Task {
            id: "B0001-T01".to_string(),
            blueprint: "B0001".to_string(),
            title: "Test Task".to_string(),
            status: TaskStatus::Pending,
            depends_on: vec![],
            blocks: vec!["B0001-T02".to_string()],
            ears_requirements: vec!["The system shall work.".to_string()],
            ..Default::default()
        };

        write_task(file.path(), &task).unwrap();

        let read_back = read_task(file.path()).unwrap();
        assert_eq!(task, read_back);
    }

    #[test]
    fn test_read_write_blueprint_success() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        let task_file = tasks_dir.join("B0001-T01.json");
        std::fs::write(task_file, "{}").unwrap();

        let manifest_path = blueprint_dir.join("manifest.json");
        let mut blueprint = Blueprint {
            id: "B0001".to_string(),
            title: "Test Blueprint".to_string(),
            specification: "S0001".to_string(),
            ..Default::default()
        };

        write_blueprint(&manifest_path, &blueprint).unwrap();

        let read_back = read_blueprint(&manifest_path).unwrap();
        blueprint.tasks = vec!["B0001-T01".to_string()];
        assert_eq!(blueprint, read_back);
    }

    #[test]
    fn test_read_blueprint_invalid_json() {
        let mut file = NamedTempFile::new().unwrap();
        let content = r#"{ "id": "B0001", "invalid": true }"#;
        file.write_all(content.as_bytes()).unwrap();

        let result = read_blueprint(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_non_existent_file() {
        let path = Path::new("non_existent_file.json");
        let result = read_manifest(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_to_invalid_path() {
        let path = Path::new("/non_existent_dir/file.json");
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: ProjectPhase::Implementation,
            specifications: vec![],
            ..Default::default()
        };
        let result = write_manifest(path, &manifest);
        assert!(result.is_err());
    }

    #[test]
    fn test_atomic_transaction_success() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: ProjectPhase::Implementation,
            specifications: vec![],
            ..Default::default()
        };
        write_manifest(file.path(), &manifest).unwrap();

        let tx = AtomicTransaction::new(file.path());
        tx.execute(|m: &mut Manifest| {
            m.project = "Updated".to_string();
            Ok(())
        })
        .unwrap();

        let read_back = read_manifest(file.path()).unwrap();
        assert_eq!(read_back.project, "Updated");
    }

    #[test]
    fn test_status_display() {
        // TaskStatus
        assert_eq!(TaskStatus::Pending.to_string(), "PENDING");
        assert_eq!(TaskStatus::Ready.to_string(), "READY");
        assert_eq!(TaskStatus::InProgress.to_string(), "IN_PROGRESS");
        assert_eq!(TaskStatus::Review.to_string(), "REVIEW");
        assert_eq!(TaskStatus::Completed.to_string(), "COMPLETED");
        assert_eq!(TaskStatus::Stuck.to_string(), "STUCK");
        assert_eq!(TaskStatus::Deprecated.to_string(), "DEPRECATED");
        assert_eq!(TaskStatus::DeadLetter.to_string(), "DEAD-LETTER");

        // BlueprintStatus
        assert_eq!(BlueprintStatus::Draft.to_string(), "DRAFT");
        assert_eq!(BlueprintStatus::Proposed.to_string(), "PROPOSED");
        assert_eq!(BlueprintStatus::Approved.to_string(), "APPROVED");
        assert_eq!(
            BlueprintStatus::Implementation.to_string(),
            "IMPLEMENTATION"
        );
        assert_eq!(BlueprintStatus::Verified.to_string(), "VERIFIED");
        assert_eq!(BlueprintStatus::Deprecated.to_string(), "DEPRECATED");

        // ProjectPhase
        assert_eq!(ProjectPhase::Bootstrapping.to_string(), "BOOTSTRAPPING");
        assert_eq!(ProjectPhase::Vision.to_string(), "VISION");
        assert_eq!(ProjectPhase::Planning.to_string(), "PLANNING");
        assert_eq!(ProjectPhase::Implementation.to_string(), "IMPLEMENTATION");
        assert_eq!(ProjectPhase::Review.to_string(), "REVIEW");
        assert_eq!(ProjectPhase::Stabilization.to_string(), "STABILIZATION");
        assert_eq!(ProjectPhase::Idle.to_string(), "IDLE");
    }

    #[test]
    fn test_blueprint_compute_status_no_parent_or_dir() {
        let blueprint = Blueprint {
            id: "B1".to_string(),
            ..Default::default()
        };

        // No parent (root path)
        assert_eq!(
            blueprint.compute_status(Path::new("/")).unwrap(),
            BlueprintStatus::Draft
        );

        // Parent exists but tasks dir doesn't
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("manifest.json");
        assert_eq!(
            blueprint.compute_status(&path).unwrap(),
            BlueprintStatus::Draft
        );
    }

    #[test]
    fn test_read_blueprint_no_tasks_dir() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("manifest.json");
        let content = r#"{"id": "B1", "title": "T", "specification": "S"}"#;
        std::fs::write(&path, content).unwrap();

        let blueprint = read_blueprint(&path).unwrap();
        assert!(blueprint.tasks.is_empty());
    }

    #[test]
    fn test_task_status_validation() {
        let task_json = r#"{
            "id": "T1",
            "blueprint": "B1",
            "title": "Task",
            "status": "INVALID",
            "depends_on": [],
            "blocks": [],
            "ears_requirements": []
        }"#;
        let result: serde_json::Result<Task> = serde_json::from_str(task_json);
        assert!(result.is_err(), "Invalid status should be rejected");
    }

    #[test]
    fn test_atomic_transaction_concurrent() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            status: ProjectPhase::Implementation,
            specifications: vec![],
            ..Default::default()
        };
        write_manifest(file.path(), &manifest).unwrap();

        let path = file.path().to_path_buf();
        let barrier = Arc::new(Barrier::new(2));
        let b1 = barrier.clone();
        let b2 = barrier.clone();

        let p1 = path.clone();
        let handle = thread::spawn(move || {
            let tx = AtomicTransaction::new(&p1);
            tx.execute(|m: &mut Manifest| {
                m.project = "Thread 1".to_string();
                b1.wait(); // Wait for thread 2 to reach the lock
                std::thread::sleep(std::time::Duration::from_millis(50));
                Ok(())
            })
            .unwrap();
        });

        b2.wait(); // Wait for thread 1 to have the lock
        let tx = AtomicTransaction::new(&path);
        // This should block until thread 1 is done
        tx.execute(|m: &mut Manifest| {
            assert_eq!(m.project, "Thread 1");
            m.project = "Thread 2".to_string();
            Ok(())
        })
        .unwrap();

        handle.join().unwrap();

        let final_manifest = read_manifest(file.path()).unwrap();
        assert_eq!(final_manifest.project, "Thread 2");
    }

    #[test]
    fn test_specification_entry_compute_status_fallback() {
        let sandbox = crate::sandbox::Sandbox::new();
        let spec = SpecificationEntry {
            id: "S1".to_string(),
            title: "T".to_string(),
            file: "F".to_string(),
            status: Some(BlueprintStatus::Proposed),
            blueprint: None,
        };
        // If status is NOT empty and no blueprint, it returns the status
        assert_eq!(
            spec.compute_status(sandbox.path().as_path()).unwrap(),
            BlueprintStatus::Proposed
        );
    }

    #[test]
    fn test_manifest_status_computation_empty() {
        let sandbox = crate::sandbox::Sandbox::new();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![],
            ..Default::default()
        };
        assert_eq!(
            manifest.compute_status(sandbox.path().as_path()).unwrap(),
            ProjectPhase::Idle
        );
    }

    #[test]
    fn test_manifest_status_computation_all_pending() {
        let sandbox = crate::sandbox::Sandbox::new();
        let manifest = Manifest {
            project: "Forge".to_string(),
            version: "0.1.0".to_string(),
            specifications: vec![
                SpecificationEntry {
                    id: "S1".to_string(),
                    status: Some(BlueprintStatus::Draft),
                    ..Default::default()
                },
                SpecificationEntry {
                    id: "S2".to_string(),
                    status: Some(BlueprintStatus::Draft),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            manifest.compute_status(sandbox.path().as_path()).unwrap(),
            ProjectPhase::Planning
        );
    }

    #[test]
    fn test_blueprint_status_computation_invalid_task() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        std::fs::write(tasks_dir.join("invalid.json"), "{ invalid json }").unwrap();

        let blueprint = Blueprint {
            id: "B1".to_string(),

            status: Some(BlueprintStatus::Approved),

            ..Default::default()
        };

        let manifest_path = blueprint_dir.join("manifest.json");
        // Invalid task should lead to "Implementation" because one task is "Stuck" (not Completed)
        assert_eq!(
            blueprint.compute_status(&manifest_path).unwrap(),
            BlueprintStatus::Implementation
        );
    }

    #[test]
    fn test_blueprint_status_computation_no_tasks() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint = Blueprint {
            id: "B1".to_string(),
            ..Default::default()
        };
        let manifest_path = temp_dir.path().join("manifest.json");
        assert_eq!(
            blueprint.compute_status(&manifest_path).unwrap(),
            BlueprintStatus::Draft
        );
    }

    #[test]
    fn test_blueprint_status_computation_implementation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let blueprint_dir = temp_dir.path().to_path_buf();
        let tasks_dir = blueprint_dir.join("tasks");
        std::fs::create_dir_all(&tasks_dir).unwrap();

        // Mixed COMPLETED and PENDING -> Implementation
        let t1 = Task {
            id: "T1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };
        std::fs::write(
            tasks_dir.join("T1.json"),
            serde_json::to_string(&t1).unwrap(),
        )
        .unwrap();
        std::fs::write(
            tasks_dir.join("T2.json"),
            serde_json::to_string(&t2).unwrap(),
        )
        .unwrap();

        let blueprint = Blueprint {
            id: "B1".to_string(),
            status: Some(BlueprintStatus::Approved),
            ..Default::default()
        };
        let manifest_path = blueprint_dir.join("manifest.json");
        assert_eq!(
            blueprint.compute_status(&manifest_path).unwrap(),
            BlueprintStatus::Implementation
        );
    }

    #[test]
    fn test_specification_entry_compute_status_no_blueprint_file() {
        let sandbox = crate::sandbox::Sandbox::new();
        let spec = SpecificationEntry {
            id: "S1".to_string(),
            blueprint: Some("B_MISSING".to_string()),
            status: Some(BlueprintStatus::Deprecated),
            ..Default::default()
        };
        // Blueprint ID exists but the manifest.json file doesn't
        assert_eq!(
            spec.compute_status(sandbox.path().as_path()).unwrap(),
            BlueprintStatus::Deprecated
        );
    }

    #[test]
    fn test_read_json_errors() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("missing.json");

        // File missing
        let result = read_json::<Manifest>(&path);
        assert!(result.is_err());

        // Invalid JSON
        let path = temp.path().join("invalid.json");
        std::fs::write(&path, "{").unwrap();
        let result = read_json::<Manifest>(&path);
        assert!(result.is_err());
    }

    #[test]
    fn test_blueprint_status_rankings() {
        assert!(BlueprintStatus::Draft.rank() < BlueprintStatus::Proposed.rank());
        assert!(BlueprintStatus::Proposed.rank() < BlueprintStatus::Approved.rank());
        assert!(BlueprintStatus::Approved.rank() < BlueprintStatus::Implementation.rank());
        assert!(BlueprintStatus::Implementation.rank() < BlueprintStatus::Verified.rank());
        assert!(BlueprintStatus::Verified.rank() < BlueprintStatus::Deprecated.rank());
    }

    #[test]
    fn test_compute_status_empty_tasks() {
        let mut blueprint = Blueprint {
            id: "B-EMPTY".to_string(),
            status: Some(BlueprintStatus::Approved),
            ..Default::default()
        };
        // Should return the manual status if no tasks found in the directory
        // Status must not be Draft or Proposed to reach the empty check
        let temp = tempfile::tempdir().unwrap();
        let status = blueprint.compute_status(temp.path()).unwrap();
        assert_eq!(status, BlueprintStatus::Approved);

        blueprint.status = Some(BlueprintStatus::Verified);
        let status = blueprint.compute_status(temp.path()).unwrap();
        assert_eq!(status, BlueprintStatus::Verified);
    }

    #[test]
    fn test_write_task_commits_status_change() {
        use std::process::Command;
        let temp = tempfile::tempdir().unwrap();
        let repo_path = temp.path();

        // Init git repo
        Command::new("git")
            .arg("init")
            .current_dir(repo_path)
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();

        // Initial commit
        Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["commit", "--allow-empty", "-m", "init"])
            .output()
            .unwrap();

        let task_path = repo_path.join("task.json");
        let task = Task {
            id: "T1".to_string(),
            status: TaskStatus::Pending,
            ..Default::default()
        };

        // Write initial task
        write_task(&task_path, &task).unwrap();

        // Ensure it is tracked
        Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["add", "task.json"])
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["commit", "-m", "add task"])
            .output()
            .unwrap();

        // Update task status
        let mut updated_task = task.clone();
        updated_task.status = TaskStatus::InProgress;
        write_task(&task_path, &updated_task).unwrap();

        // Verify commit happened
        let log = Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["log", "-1", "--pretty=%s"])
            .output()
            .unwrap();
        let msg = String::from_utf8_lossy(&log.stdout).trim().to_string();
        assert_eq!(msg, "docs(T1): promote to IN_PROGRESS");

        // Update task without status change
        let mut updated_task_2 = updated_task.clone();
        updated_task_2.title = "New Title".to_string();
        write_task(&task_path, &updated_task_2).unwrap();

        // Verify NO new commit (msg should be same as before)
        let log = Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["log", "-1", "--pretty=%s"])
            .output()
            .unwrap();
        let msg = String::from_utf8_lossy(&log.stdout).trim().to_string();
        assert_eq!(msg, "docs(T1): promote to IN_PROGRESS");

        // But the file should have changed (uncommitted changes)
        let status = Command::new("git")
            .arg("-C")
            .arg(repo_path)
            .args(["status", "--porcelain"])
            .output()
            .unwrap();
        assert!(!status.stdout.is_empty());
    }

    #[test]
    fn test_facility_config_retention() {
        let json = r#"{
            "retention": {
                "archive_retention_days": 30
            }
        }"#;
        let config: FacilityConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.retention.unwrap().archive_retention_days, 30);
    }

    #[test]
    fn test_compute_status_all_deprecated_tasks() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("manifest.json");
        let tasks_dir = temp.path().join("tasks");
        fs::create_dir_all(&tasks_dir).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        fs::write(
            tasks_dir.join("T1.json"),
            serde_json::to_string(&t1).unwrap(),
        )
        .unwrap();
        fs::write(
            tasks_dir.join("T2.json"),
            serde_json::to_string(&t2).unwrap(),
        )
        .unwrap();

        let blueprint = Blueprint {
            id: "B1".to_string(),
            status: Some(BlueprintStatus::Approved),
            ..Default::default()
        };
        assert_eq!(
            blueprint.compute_status(&path).unwrap(),
            BlueprintStatus::Deprecated
        );
    }

    #[test]
    fn test_compute_status_with_deprecated_tasks() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("manifest.json");
        let tasks_dir = temp.path().join("tasks");
        fs::create_dir_all(&tasks_dir).unwrap();

        let t1 = Task {
            id: "T1".to_string(),
            status: TaskStatus::Completed,
            ..Default::default()
        };
        let t2 = Task {
            id: "T2".to_string(),
            status: TaskStatus::Deprecated,
            ..Default::default()
        };
        fs::write(
            tasks_dir.join("T1.json"),
            serde_json::to_string(&t1).unwrap(),
        )
        .unwrap();
        fs::write(
            tasks_dir.join("T2.json"),
            serde_json::to_string(&t2).unwrap(),
        )
        .unwrap();

        let blueprint = Blueprint {
            id: "B1".to_string(),
            status: Some(BlueprintStatus::Approved),
            ..Default::default()
        };
        assert_eq!(
            blueprint.compute_status(&path).unwrap(),
            BlueprintStatus::Verified
        );
    }

    #[test]
    fn test_task_pulse_io() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let task_id = "T1";

        // 1. Read missing (should return default)
        let pulse = TaskPulse::read(project_root, task_id).unwrap();
        assert_eq!(pulse, TaskPulse::default());

        // 2. Write and Read
        let mut pulse = TaskPulse::default();
        pulse.memory.push(Lesson {
            agent: "smith".to_string(),
            timestamp_secs: 100,
            insight: "test".to_string(),
            category: "technical".to_string(),
        });
        pulse.write(project_root, task_id).unwrap();
        
        let read_back = TaskPulse::read(project_root, task_id).unwrap();
        assert_eq!(pulse, read_back);

        // 3. Delete
        TaskPulse::delete(project_root, task_id).unwrap();
        let after_delete = TaskPulse::read(project_root, task_id).unwrap();
        assert_eq!(after_delete, TaskPulse::default());
    }

    #[test]
    fn test_manifest_compute_status_error() {
        let sandbox = crate::sandbox::Sandbox::new();
        let project_root = sandbox.path();
        let manifest = Manifest {
            specifications: vec![SpecificationEntry {
                blueprint: Some("INVALID".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        // Should handle errors during computation if manifest points to corrupt data
        let _ = manifest.compute_status(project_root.as_path());
    }

    #[test]
    fn test_task_lease_renew() {
        let mut task = Task::default();
        let mut pulse = TaskPulse::default();
        
        // 1. Acquire
        assert!(task.lease_task(&mut pulse, "agent1", 100));
        
        // 2. Renew
        assert!(task.lease_task(&mut pulse, "agent1", 200));
        
        // 3. Expired renew by another
        pulse.lease.as_mut().unwrap().expires_at_secs = 0;
        assert!(task.lease_task(&mut pulse, "agent2", 100));
        assert_eq!(pulse.lease.as_ref().unwrap().agent, "agent2");
    }

    #[test]
    fn test_blueprint_compute_status_missing_manifest() {
        let temp = tempdir().unwrap();
        let blueprint = Blueprint { id: "B1".to_string(), status: Some(BlueprintStatus::Approved), ..Default::default() };
        // manifest path points to non-existent file
        let path = temp.path().join("missing.json");
        // Should return manual status if path doesn't help find tasks
        assert_eq!(blueprint.compute_status(&path).unwrap(), BlueprintStatus::Approved);
    }
}

#[cfg(test)]
mod stress_tests {
    use super::*;
    use std::sync::{Arc, Barrier};
    use std::thread;
    use tempfile::NamedTempFile;

    #[test]
    fn test_registry_stress_concurrency() {
        let file = NamedTempFile::new().unwrap();
        let manifest = Manifest {
            project: "StressTest".to_string(),
            version: "0.1.0".to_string(),
            ..Default::default()
        };
        write_manifest(file.path(), &manifest).unwrap();

        let num_threads = 20;
        let iterations = 50;
        let barrier = Arc::new(Barrier::new(num_threads));
        let path = file.path().to_path_buf();

        let mut handles = vec![];
        for i in 0..num_threads {
            let b = barrier.clone();
            let p = path.clone();
            handles.push(thread::spawn(move || {
                b.wait();
                for j in 0..iterations {
                    let tx = AtomicTransaction::new(&p);
                    tx.execute(|m: &mut Manifest| {
                        m.version = format!("{}-{}", i, j);
                        Ok(())
                    })
                    .unwrap();
                }
            }));
        }

        for handle in handles {
            handle.join().unwrap();
        }

        let final_manifest = read_manifest(file.path()).unwrap();
        assert!(final_manifest.project == "StressTest");
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    // Helper for generating random JSON values (excluding arbitrary floats for precision stability)
    fn any_json() -> impl Strategy<Value = serde_json::Value> {
        prop_oneof![
            any::<bool>().prop_map(serde_json::Value::Bool),
            any::<i64>().prop_map(|i| serde_json::Value::Number(serde_json::Number::from(i))),
            ".*".prop_map(serde_json::Value::String),
        ]
    }

    impl Arbitrary for Task {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                (
                    ".*", // id
                    ".*", // blueprint
                    ".*", // title
                    any::<TaskStatus>(),
                ),
                (
                    prop::collection::vec(".*", 0..5),  // depends_on
                    prop::collection::vec(".*", 0..5),  // blocks
                    prop::collection::vec(".*", 0..10), // ears_requirements
                    prop::collection::vec(".*", 0..5),  // bdd_scenarios
                ),
                (
                    prop::collection::vec(any::<Finding>(), 0..5),
                    prop::option::of(any::<ReviewPackage>()),
                ),
            )
                .prop_map(
                    |(
                        (id, blueprint, title, status),
                        (depends_on, blocks, ears_requirements, bdd_scenarios),
                        (findings, review),
                    )| {
                        Task {
                            id,
                            blueprint,
                            title,
                            status,
                            depends_on,
                            blocks,
                            ears_requirements,
                            bdd_scenarios,
                            findings,
                            review,
                        }
                    },
                )
                .boxed()
        }
    }

    impl Arbitrary for Lease {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (".*", any::<u64>())
                .prop_map(|(agent, expires_at_secs)| Lease {
                    agent,
                    expires_at_secs,
                })
                .boxed()
        }
    }

    impl Arbitrary for ReviewPackage {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*",                                          // summary
                prop::collection::btree_map(".*", ".*", 0..5), // traceability
                prop::collection::btree_map(".*", ".*", 0..5), // quality_gates
                ".*",                                          // verdict
            )
                .prop_map(
                    |(summary, traceability, quality_gates, verdict)| ReviewPackage {
                        summary,
                        traceability,
                        quality_gates,
                        verdict,
                    },
                )
                .boxed()
        }
    }

    impl Arbitrary for PulseContext {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*", // current_phase
                prop::option::of(any::<AgentRole>()),
                prop::collection::vec(".*", 0..10), // completed_steps
                prop::option::of(any::<ErrorContext>()),
                prop::collection::vec(".*", 0..10), // planned_steps
                0..10u32,                           // failure_count
            )
                .prop_map(
                    |(
                        current_phase,
                        assigned_role,
                        completed_steps,
                        last_error,
                        planned_steps,
                        failure_count,
                    )| {
                        PulseContext {
                            current_phase,
                            assigned_role,
                            completed_steps,
                            last_error,
                            planned_steps,
                            failure_count,
                        }
                    },
                )
                .boxed()
        }
    }

    impl Arbitrary for ErrorContext {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*",          // agent
                0..1000000u64, // timestamp_secs
                ".*",          // message
                0..5u32,       // retry_count
                prop::option::of(any_json()),
            )
                .prop_map(
                    |(agent, timestamp_secs, message, retry_count, diagnostic_data)| ErrorContext {
                        agent,
                        timestamp_secs,
                        message,
                        retry_count,
                        diagnostic_data,
                    },
                )
                .boxed()
        }
    }

    impl Arbitrary for Finding {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*",          // agent
                0..1000000u64, // timestamp_secs
                ".*",          // verdict
                ".*",          // details
                prop::option::of(any_json()),
            )
                .prop_map(|(agent, timestamp_secs, verdict, details, data)| Finding {
                    agent,
                    timestamp_secs,
                    verdict,
                    details,
                    data,
                })
                .boxed()
        }
    }

    impl Arbitrary for Lesson {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*",          // agent
                0..1000000u64, // timestamp_secs
                ".*",          // insight
                ".*",          // category
            )
                .prop_map(|(agent, timestamp_secs, insight, category)| Lesson {
                    agent,
                    timestamp_secs,
                    insight,
                    category,
                })
                .boxed()
        }
    }

    impl Arbitrary for Checkpoint {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                0..1000000u64, // timestamp_secs
                ".*",          // phase
                ".*",          // description
                prop::option::of(any_json()),
            )
                .prop_map(|(timestamp_secs, phase, description, data)| Checkpoint {
                    timestamp_secs,
                    phase,
                    description,
                    data,
                })
                .boxed()
        }
    }

    impl Arbitrary for Blueprint {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*", // id
                ".*", // title
                ".*", // specification
                prop::option::of(any::<BlueprintStatus>()),
                prop::collection::vec(".*", 0..10), // tasks
            )
                .prop_map(|(id, title, specification, status, tasks)| Blueprint {
                    id,
                    title,
                    specification,
                    status,
                    tasks,
                })
                .boxed()
        }
    }

    impl Arbitrary for SpecificationEntry {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*",                                       // id
                ".*",                                       // title
                ".*",                                       // file
                prop::option::of(".*"),                     // blueprint
                prop::option::of(any::<BlueprintStatus>()), // status
            )
                .prop_map(|(id, title, file, blueprint, status)| SpecificationEntry {
                    id,
                    title,
                    file,
                    blueprint,
                    status,
                })
                .boxed()
        }
    }

    impl Arbitrary for Manifest {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*", // project
                ".*", // version
                any::<FacilityConfig>(),
                prop::collection::vec(any::<SpecificationEntry>(), 0..5),
            )
                .prop_map(|(project, version, config, specifications)| Manifest {
                    project,
                    version,
                    config,
                    specifications,
                    status: ProjectPhase::default(),
                })
                .boxed()
        }
    }

    impl Arbitrary for FacilityConfig {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                prop::collection::btree_map(".*", ".*", 0..5), // gates
                any::<TechnologyStack>(),
                prop::option::of(any::<RetentionPolicy>()),
                prop::option::of(any::<PurityConfig>()),
            )
                .prop_map(|(gates, stack, retention, purity)| FacilityConfig {
                    gates,
                    stack: Some(stack),
                    retention,
                    purity,
                })
                .boxed()
        }
    }

    impl Arbitrary for PurityConfig {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                prop::collection::vec(".*", 0..3), // pure_directories
                prop::collection::vec(".*", 0..5), // forbidden_patterns
                prop::collection::vec(".*", 0..3), // extensions
            )
                .prop_map(
                    |(pure_directories, forbidden_patterns, extensions)| PurityConfig {
                        pure_directories,
                        forbidden_patterns,
                        extensions,
                    },
                )
                .boxed()
        }
    }

    impl Arbitrary for TechnologyStack {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*", // name
                prop::collection::vec(any::<StackDependency>(), 0..5),
            )
                .prop_map(|(name, dependencies)| TechnologyStack { name, dependencies })
                .boxed()
        }
    }

    impl Arbitrary for StackDependency {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (
                ".*",                              // name
                ".*",                              // cmd
                prop::collection::vec(".*", 0..5), // args
            )
                .prop_map(|(name, cmd, args)| StackDependency { name, cmd, args })
                .boxed()
        }
    }

    impl Arbitrary for RetentionPolicy {
        type Parameters = ();
        type Strategy = BoxedStrategy<Self>;
        fn arbitrary_with(_: Self::Parameters) -> Self::Strategy {
            (0..365u64)
                .prop_map(|archive_retention_days| RetentionPolicy {
                    archive_retention_days,
                })
                .boxed()
        }
    }

    proptest! {
        #[test]
        fn test_task_serialization_roundtrip(task in any::<Task>()) {
            let serialized = serde_json::to_string(&task).unwrap();
            let deserialized: Task = serde_json::from_str(&serialized).unwrap();
            assert_eq!(task, deserialized);
        }

        #[test]
        fn test_blueprint_serialization_roundtrip(blueprint in any::<Blueprint>()) {
            let serialized = serde_json::to_string(&blueprint).unwrap();
            let deserialized: Blueprint = serde_json::from_str(&serialized).unwrap();
            let mut expected = blueprint.clone();
            expected.tasks = vec![];
            assert_eq!(expected, deserialized);
        }

        #[test]
        fn test_manifest_serialization_roundtrip(manifest in any::<Manifest>()) {
            let serialized = serde_json::to_string(&manifest).unwrap();
            let deserialized: Manifest = serde_json::from_str(&serialized).unwrap();
            assert_eq!(manifest, deserialized);
        }

        #[test]
        fn test_lease_serialization_roundtrip(lease in any::<Lease>()) {
            let serialized = serde_json::to_string(&lease).unwrap();
            let deserialized: Lease = serde_json::from_str(&serialized).unwrap();
            assert_eq!(lease, deserialized);
        }
    }
}
