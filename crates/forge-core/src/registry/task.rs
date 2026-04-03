use crate::pure::task_machine::TaskStatus;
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

pub fn read_task(path: &Path) -> Result<Task> {
    read_registry(path)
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

        // Find the actual path that was written to
        let toon_path = path.with_extension("toon");
        let json_path = path.with_extension("json");
        let actual_path = if toon_path.exists() {
            &toon_path
        } else if json_path.exists() {
            &json_path
        } else {
            // This case should be handled by AtomicTransaction (it writes to toon if new)
            &toon_path
        };

        // Attempt to commit
        if let Some(repo_root) = WorkspaceManager::find_git_root_from(actual_path) {
            let ws = WorkspaceManager::new(&repo_root);
            // We ignore errors here as per requirement: "gracefully skip commits... or when no changes are detected"
            let _ = ws.commit_file(actual_path, &message);
        }
    }

    Ok(())
}
