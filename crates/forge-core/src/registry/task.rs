use crate::pure::task_machine::{AgentRole, TaskStatus};
use crate::registry::pulse::{Finding, Lease, ReviewPackage, TaskPulse};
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

    let tx = AtomicTransaction::new(path);

    tx.execute(|t: &mut Task| {
        if t.status != from_status {
            return Err(anyhow::anyhow!("STATUS_MISMATCH"));
        }
        t.status = to_status;
        Ok(())
    })?;

    commit_task_promotion(path, global_id.unwrap_or("task"), to_status, global_id)?;

    Ok(())
}

pub fn read_task(path: &Path) -> Result<Task> {
    read_registry(path)
}

pub fn write_task(path: &Path, task: &Task, global_id: Option<&str>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let old_task: Option<Task> = read_task(path).ok();

    let tx = AtomicTransaction::new(path);

    tx.execute(|t: &mut Task| {
        *t = task.clone();
        Ok(())
    })?;

    if let Some(old) = old_task
        && old.status != task.status
    {
        commit_task_promotion(path, &task.id, task.status, global_id)?;
    }

    Ok(())
}

pub fn patch_task(path: &Path, patch: serde_json::Value, global_id: Option<&str>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let old_task: Option<Task> = read_task(path).ok();

    let tx = AtomicTransaction::new(path);

    tx.execute_patch(patch.clone())?;

    // Attempt to detect status promotion for commit message (RE-31)
    if let Some(old) = old_task {
        let new_status = if let Some(status_val) = patch.get("status") {
            // Case 1: Simple object patch {"status": "READY"}
            serde_json::from_value::<TaskStatus>(status_val.clone()).ok()
        } else if let Some(ops) = patch.as_array() {
            // Case 2: RFC 6902 patch [{"op": "replace", "path": "/status", "value": "READY"}]
            ops.iter()
                .find(|op| op["path"] == "/status" && (op["op"] == "replace" || op["op"] == "add"))
                .and_then(|op| serde_json::from_value::<TaskStatus>(op["value"].clone()).ok())
        } else {
            None
        };

        if let Some(status) = new_status
            && old.status != status
        {
            commit_task_promotion(path, &old.id, status, global_id)?;
        }
    }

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
