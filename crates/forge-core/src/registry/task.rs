use crate::pure::task_machine::{AgentRole, TaskStatus};
use crate::registry::pulse::{Lease, TaskPulse};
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

    /// Computed at runtime from pulse state. Persisted for terminal states.
    #[serde(default)]
    pub status: TaskStatus,
}

impl Task {
    /// Checks if the task is currently leased and the lease has not expired.
    pub fn is_leased(&self, pulse: &TaskPulse) -> bool {
        if let Some(lease_val) = pulse.extra.get("lease")
            && let Ok(lease) = serde_json::from_value::<Lease>(lease_val.clone())
        {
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
        if self.is_leased(pulse)
            && let Some(lease_val) = pulse.extra.get("lease")
            && let Ok(lease) = serde_json::from_value::<Lease>(lease_val.clone())
            && lease.agent != agent
        {
            return false;
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let lease = Lease {
            agent: agent.to_string(),
            expires_at_secs: now + duration_secs,
            ..Default::default()
        };
        pulse
            .extra
            .insert("lease".to_string(), serde_json::to_value(lease).unwrap());
        true
    }

    /// Explicitly releases a lease.
    pub fn release_lease(&mut self, pulse: &mut TaskPulse) {
        pulse.extra.remove("lease");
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

    if !path.exists() {
        return Err(anyhow::anyhow!("Task file not found at {:?}", path));
    }

    let Some(gid) = global_id else {
        return Err(anyhow::anyhow!("global_id is required for transition_task"));
    };

    // Verify dependency constraints for PENDING -> READY (S0012 2.6)
    if from_status == TaskStatus::Pending
        && to_status == TaskStatus::Ready
        && let Ok(task) = read_registry::<Task>(path)
    {
        for dep_id in &task.depends_on {
            let dep_path = path.with_file_name(format!("{}.json", dep_id));
            // Actually, we need the correct global_id for the dependency.
            // gid is Sxxx-Byyy-Tzz.
            let parts: Vec<&str> = gid.split('-').collect();
            if parts.len() >= 2 {
                let dep_gid = format!("{}-{}-{}", parts[0], parts[1], dep_id);
                let dep_status = get_task_status(&dep_path, &dep_gid);
                if dep_status != TaskStatus::Completed {
                    return Err(anyhow::anyhow!(
                        "INVALID_TRANSITION: Dependency {} is not COMPLETED (current: {})",
                        dep_id,
                        dep_status
                    ));
                }
            }
        }
    }

    let Some(forge_root) = WorkspaceManager::find_forge_root_from(path) else {
        return Err(anyhow::anyhow!(
            "Could not find forge root for path {:?}",
            path
        ));
    };

    // Task definition itself is immutable (RE-21, RE-29).
    // We only update the status in the pulse state.
    let pulse_dir = forge_root.join("forge/.runtime/tasks").join(gid);
    let _ = std::fs::create_dir_all(&pulse_dir);

    let pulse_path = pulse_dir.join("pulse.json");
    let tx = AtomicTransaction::new(&pulse_path);
    tx.execute(|p: &mut TaskPulse| {
        let mut ctx = p.context.take().unwrap_or_default();
        let current_status = ctx.status.unwrap_or_else(|| {
            // If not in pulse, fallback to task file status
            if let Ok(task) = read_registry::<Task>(path) {
                task.status
            } else {
                TaskStatus::Pending
            }
        });

        if current_status != from_status {
            // Re-insert context before failing
            ctx.status = Some(current_status);
            p.context = Some(ctx);
            return Err(anyhow::anyhow!("STATUS_MISMATCH"));
        }

        ctx.status = Some(to_status);

        // Ground the pulse phase for non-loop statuses (S0012)
        match to_status {
            TaskStatus::Ready
                if ctx.phase == crate::pure::task_machine::PulsePhase::Idle
                    || ctx.phase == crate::pure::task_machine::PulsePhase::Proposed =>
            {
                ctx.phase = crate::pure::task_machine::PulsePhase::Idle;
            }
            TaskStatus::Proposed => {
                ctx.phase = crate::pure::task_machine::PulsePhase::Proposed;
            }
            TaskStatus::Completed
            | TaskStatus::Deprecated
            | TaskStatus::DeadLetter
            | TaskStatus::Stuck
            | TaskStatus::Approved => {
                ctx.phase = crate::pure::task_machine::PulsePhase::Idle;
            }
            _ => {
                // For IN_PROGRESS and REVIEW, the internal PulseMachine handles phase transitions
            }
        }

        p.context = Some(ctx);
        Ok(())
    })?;

    // Also update the manifest (Durable Authority) (S0012-B001-T11)
    let manifest_path = forge_root.join("forge/registry/manifest.json");
    if manifest_path.exists() {
        let tx = AtomicTransaction::new(&manifest_path);
        let parts: Vec<&str> = gid.split('-').collect();
        if parts.len() >= 3 {
            let spec_id = parts[0];
            let bp_id = parts[1];
            let t_id = parts[2];

            let _ = tx.execute(|m: &mut crate::registry::manifest::Manifest| {
                for spec in &mut m.specifications {
                    if spec.id == spec_id {
                        for bp in &mut spec.blueprints {
                            if bp.id == bp_id {
                                for task_entry in &mut bp.tasks {
                                    if task_entry.id == t_id {
                                        task_entry.status = to_status;
                                        return Ok(());
                                    }
                                }
                            }
                        }
                    }
                }
                Ok(())
            });
        }
    }

    // Also update the task file on disk (for migration/tests)
    if let Ok(mut task) = read_registry::<Task>(path) {
        task.status = to_status;
        let _ = write_task(path, &task, global_id);
    }

    commit_task_promotion(path, gid, to_status, global_id)?;

    Ok(())
}

pub fn read_task(path: &Path) -> Result<Task> {
    let mut task: Task = read_registry(path)?;

    // Infer specification and blueprint from path if missing
    if task.specification.is_empty() || task.blueprint.is_empty() {
        let mut current = path;
        let mut t_id = String::new();
        let mut b_id = String::new();
        let mut s_id = String::new();

        // Path: .../specifications/<S>/blueprints/<B>/tasks/<T>.json
        let mut in_standard_hierarchy = false;
        while let Some(parent) = current.parent() {
            if parent.ends_with("tasks") {
                in_standard_hierarchy = true;
            } else if let Some(grandparent) = parent.parent() {
                if grandparent.ends_with("blueprints") {
                    // parent is <B>/
                    if b_id.is_empty() {
                        b_id = parent
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                    }
                } else if let Some(greatgrandparent) = grandparent.parent()
                    && greatgrandparent.ends_with("specifications")
                {
                    // grandparent is <S>/
                    if s_id.is_empty() {
                        s_id = grandparent
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                    }
                }
            }
            current = parent;
        }

        if in_standard_hierarchy && let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            t_id = stem.to_string();
        }

        if task.specification.is_empty() {
            task.specification = s_id.clone();
        }
        if task.blueprint.is_empty() {
            task.blueprint = b_id.clone();
        }
        if task.id.is_empty() {
            task.id = t_id.clone();
        }
    }

    // Compute runtime fields from pulse state or manifest (Source of Truth).
    if let Some(_root) = WorkspaceManager::find_forge_root_from(path) {
        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        task.status = get_task_status(path, &global_id);
    }

    Ok(task)
}

pub fn get_task_status(path: &Path, global_id: &str) -> TaskStatus {
    let mut manifest_status = None;
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let manifest_path = root.join("forge/registry/manifest.json");
        // Use read_registry directly to avoid recursion with read_manifest -> populate_computed_statuses
        if let Ok(manifest) = read_registry::<crate::registry::manifest::Manifest>(&manifest_path) {
            for spec in &manifest.specifications {
                for bp in &spec.blueprints {
                    for task_entry in &bp.tasks {
                        let gid = format!("{}-{}-{}", spec.id, bp.id, task_entry.id);
                        if gid == global_id {
                            // If manifest says COMPLETED or DEPRECATED, it is authoritative (RE-11)
                            if task_entry.status == TaskStatus::Completed
                                || task_entry.status == TaskStatus::Deprecated
                            {
                                manifest_status = Some(task_entry.status);
                            } else if task_entry.status == TaskStatus::Ready {
                                // READY in manifest is a candidate, but can be overridden by pulse IN_PROGRESS
                                manifest_status = Some(TaskStatus::Ready);
                            }
                            break;
                        }
                    }
                }
            }
        }
    }

    // Pulse Authority: If an active pulse exists, it is the absolute truth (RE-18, S0012 2.4).
    let pulse_status = if let Some(root) = WorkspaceManager::find_forge_root_from(path)
        && let Ok(pulse) = TaskPulse::read(&root, global_id)
    {
        pulse.context.and_then(|ctx| ctx.status)
    } else {
        None
    };

    if let Some(ps) = pulse_status
        && ps != TaskStatus::Pending
    {
        return ps;
    }

    // Manifest Authority: Durable ledger for non-active states.
    if let Some(status) = manifest_status {
        return status;
    }

    // Fallback to task file status (Legacy)
    if let Ok(task) = read_registry::<Task>(path) {
        return task.status;
    }

    TaskStatus::Pending
}

pub fn get_task_phase(path: &Path, global_id: &str) -> crate::pure::task_machine::PulsePhase {
    if let Some(root) = WorkspaceManager::find_forge_root_from(path)
        && let Ok(pulse) = TaskPulse::read(&root, global_id)
    {
        pulse.context.map(|ctx| ctx.phase).unwrap_or_default()
    } else {
        crate::pure::task_machine::PulsePhase::Idle
    }
}

pub fn write_task(path: &Path, task: &Task, _global_id: Option<&str>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Referential Integrity (S0012 2.6, T03)
    if task.blocks.contains(&task.id) {
        return Err(anyhow::anyhow!("SELF_REFERENCE"));
    }

    let mut deps = task.depends_on.clone();
    deps.sort();
    let original_len = deps.len();
    deps.dedup();
    if deps.len() != original_len {
        return Err(anyhow::anyhow!("DUPLICATE_DEPENDENCY"));
    }

    if let Some(parent) = path.parent() {
        for dep_id in &task.depends_on {
            let dep_path = parent.join(format!("{}.json", dep_id));
            if !dep_path.exists() {
                return Err(anyhow::anyhow!("DANGLING_REFERENCE"));
            }
        }
    }

    // Status Field Locking (T03)
    // We compute the current effective status (from pulse/archive/file)
    // and reject attempts to change it in the struct via write_task.
    if path.exists() {
        let gid_to_use = _global_id.unwrap_or("");
        let current_status = get_task_status(path, gid_to_use);
        if task.status != current_status {
            return Err(anyhow::anyhow!(
                "STATUS_FIELD_LOCKED: status modification prohibited in write_task. Use transition_task instead. (current: {}, requested: {})",
                current_status,
                task.status
            ));
        }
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

    // Reject status patches via patch_task (RE-2.1, T03)
    let status_locked_msg = "STATUS_FIELD_LOCKED: status modification prohibited in patch_task. Use transition_task instead.";
    if let Some(obj) = patch.as_object()
        && obj.contains_key("status")
    {
        return Err(anyhow::anyhow!(status_locked_msg));
    } else if let Some(arr) = patch.as_array()
        && arr.iter().any(|op| op["path"] == "/status")
    {
        return Err(anyhow::anyhow!(status_locked_msg));
    }

    tx.execute_patch(patch)?;

    Ok(())
}

pub fn commit_task_promotion(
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
