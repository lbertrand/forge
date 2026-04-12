use crate::pure::task_machine::{AgentRole, TaskStatus};
use crate::registry::pulse::{Finding, ReviewPackage, TaskPulse};
use crate::registry::utils::read_registry;
use crate::transaction::AtomicTransaction;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Task {
    pub id: String,
    pub blueprint: String,
    pub specification: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub depends_on: Vec<String>,
    pub blocks: Vec<String>,
    pub ears_requirements: Vec<String>,
    #[serde(default)]
    pub bdd_scenarios: Vec<String>,

    /// Computed at runtime from pulse state. Not persisted in task JSON.
    #[serde(skip)]
    pub status: TaskStatus,
    /// Computed at runtime from pulse state. Not persisted in task JSON.
    #[serde(skip)]
    pub findings: Vec<Finding>,
    /// Computed at runtime from pulse state. Not persisted in task JSON.
    #[serde(skip)]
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

pub fn transition_task(
    path: &Path,
    from_status: TaskStatus,
    to_status: TaskStatus,
    role: Option<AgentRole>,
    global_id: Option<&str>,
) -> Result<()> {
    use crate::pure::task_machine::TaskMachine;

    if !TaskMachine::is_transition_legal(from_status, to_status, role) {
        return Err(anyhow::anyhow!("INVALID_TRANSITION"));
    }

    let Some(gid) = global_id else {
        return Err(anyhow::anyhow!("global_id is required for transition_task"));
    };

    let Some(forge_root) = WorkspaceManager::find_forge_root_from(path) else {
        return Err(anyhow::anyhow!("Could not find forge root for path {:?}", path));
    };

    // Task definition itself is immutable (RE-21, RE-29). 
    // We only update the status in the pulse state.
    let pulse_path = forge_root.join("forge/.runtime/pulses").join(format!("{}.json", gid));
    let tx = AtomicTransaction::new(&pulse_path);

    tx.execute(|p: &mut TaskPulse| {
        let mut ctx = p.context.take().unwrap_or_default();
        if ctx.status != from_status {
            p.context = Some(ctx);
            return Err(anyhow::anyhow!("STATUS_MISMATCH"));
        }
        ctx.status = to_status;
        p.context = Some(ctx);
        Ok(())
    })?;

    commit_task_promotion(path, gid, to_status, global_id)?;

    Ok(())
}

pub fn read_task(path: &Path) -> Result<Task> {
    let mut task: Task = read_registry(path)?;
    
    // Compute runtime fields if possible
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        if let Ok(pulse) = TaskPulse::read(&root, &global_id) {
            if let Some(ctx) = pulse.context {
                task.status = ctx.status;
            }
            task.findings = pulse.findings;
            task.review = pulse.review;
        }
    }

    Ok(task)
}

pub fn get_task_status(path: &Path, global_id: &str) -> TaskStatus {
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        if let Ok(pulse) = TaskPulse::read(&root, global_id) {
            if let Some(ctx) = pulse.context {
                return ctx.status;
            }
        }
    }
    TaskStatus::Pending
}

pub fn write_task(path: &Path, task: &Task, _global_id: Option<&str>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let tx = AtomicTransaction::new(path);

    tx.execute(|t: &mut Task| {
        *t = task.clone();
        Ok(())
    })?;

    Ok(())
}

pub fn patch_task(path: &Path, patch: serde_json::Value, _global_id: Option<&str>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let tx = AtomicTransaction::new(path);

    // Reject status patches via patch_task (RE-2.1)
    if let Some(obj) = patch.as_object() {
        if obj.contains_key("status") {
             return Err(anyhow::anyhow!("ACCESS_DENIED: status modification prohibited in patch_task"));
        }
    } else if let Some(arr) = patch.as_array() {
        if arr.iter().any(|op| op["path"] == "/status") {
             return Err(anyhow::anyhow!("ACCESS_DENIED: status modification prohibited in patch_task"));
        }
    }

    tx.execute_patch(patch)?;

    Ok(())
}

fn commit_task_promotion(
    path: &Path,
    task_id: &str,
    status: TaskStatus,
    global_id: Option<&str>,
) -> Result<()> {
    let id_for_commit = global_id.unwrap_or(task_id);
    let message = format!("docs({}): promote to {}", id_for_commit, status);

    // Find the actual path that was written to
    let json_path = path.with_extension("json");
    let actual_path = if json_path.exists() { &json_path } else { path };

    // Attempt to commit
    if let Some(repo_root) = WorkspaceManager::find_git_root_from(actual_path) {
        let ws = WorkspaceManager::new(&repo_root);
        // We ignore errors here as per requirement: "gracefully skip commits... or when no changes are detected"
        let _ = ws.commit_file(actual_path, &message);
    }
    Ok(())
}

use crate::registry::pulse::Lease;
