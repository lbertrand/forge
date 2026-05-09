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
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub blocks: Vec<String>,
    pub ears_requirements: Vec<String>,
    #[serde(default)]
    pub bdd_scenarios: Vec<String>,

    /// Computed at runtime from pulse state. Not persisted in task file (S0012).
    #[serde(skip, default)]
    pub status: TaskStatus,

    /// Extra fields for machine-readable metadata. Persisted in MD comment (T09).
    #[serde(flatten, default)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Task {
    pub fn from_markdown(content: &str) -> Result<Self> {
        let mut task = Task::default();
        let mut current_section = "";

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(metadata) = trimmed.strip_prefix("<!-- FORGE_METADATA:") {
                if let Some(end_pos) = metadata.find("-->") {
                    let json_str = metadata[..end_pos].trim();
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str)
                        && let Some(obj) = val.as_object()
                    {
                        for (k, v) in obj {
                            match k.as_str() {
                                "id" => task.id = v.as_str().unwrap_or("").to_string(),
                                "blueprint" => {
                                    task.blueprint = v.as_str().unwrap_or("").to_string()
                                }
                                "specification" => {
                                    task.specification = v.as_str().unwrap_or("").to_string()
                                }
                                "depends_on" => {
                                    task.depends_on = v
                                        .as_array()
                                        .map(|a| {
                                            a.iter()
                                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                }
                                "blocks" => {
                                    task.blocks = v
                                        .as_array()
                                        .map(|a| {
                                            a.iter()
                                                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                }
                                _ => {
                                    task.extra.insert(k.clone(), v.clone());
                                }
                            }
                        }
                    }
                }
                continue;
            }

            if let Some(header) = trimmed.strip_prefix("# ") {
                if let Some(pos) = header.find(':') {
                    task.id = header[..pos].trim().to_string();
                    task.title = header[pos + 1..].trim().to_string();
                } else {
                    task.title = header.trim().to_string();
                }
            } else if let Some(stripped) = trimmed.strip_prefix("## ") {
                let section = stripped.to_lowercase();
                if section.contains("ears requirements") {
                    current_section = "ears";
                } else if section.contains("bdd scenarios") {
                    current_section = "bdd";
                } else {
                    current_section = "";
                }
            } else if let Some(stripped) = trimmed.strip_prefix("- ") {
                let item = stripped.to_string();
                match current_section {
                    "ears" => task.ears_requirements.push(item),
                    "bdd" => task.bdd_scenarios.push(item),
                    _ => {}
                }
            }
        }

        Ok(task)
    }

    pub fn to_markdown(&self) -> String {
        let mut md = format!("# {}: {}\n", self.id, self.title);

        // Metadata block (T09)
        let mut metadata = self.extra.clone();
        if !self.depends_on.is_empty() {
            metadata.insert(
                "depends_on".to_string(),
                serde_json::to_value(&self.depends_on).unwrap(),
            );
        }
        if !self.blocks.is_empty() {
            metadata.insert(
                "blocks".to_string(),
                serde_json::to_value(&self.blocks).unwrap(),
            );
        }
        if !self.specification.is_empty() {
            metadata.insert(
                "specification".to_string(),
                serde_json::to_value(&self.specification).unwrap(),
            );
        }
        if !self.blueprint.is_empty() {
            metadata.insert(
                "blueprint".to_string(),
                serde_json::to_value(&self.blueprint).unwrap(),
            );
        }

        if !metadata.is_empty() {
            md.push_str(&format!(
                "\n<!-- FORGE_METADATA: {} -->\n",
                serde_json::to_string(&metadata).unwrap()
            ));
        }

        md.push_str("\n## 1. EARS REQUIREMENTS\n");
        for req in &self.ears_requirements {
            md.push_str(&format!("- {}\n", req));
        }

        md.push_str("\n## 2. BDD SCENARIOS\n");
        for scenario in &self.bdd_scenarios {
            md.push_str(&format!("- {}\n", scenario));
        }

        md
    }
}

pub fn read_task_definition(
    project_root: &Path,
    spec_id: &str,
    bp_id: &str,
    task_id: &str,
) -> Result<String> {
    let path = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks")
        .join(format!("{}.md", task_id));

    if !path.exists() {
        return Err(anyhow::anyhow!("Task definition not found at {:?}", path));
    }

    std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("Error reading task definition: {}", e))
}

pub fn write_task_definition(
    project_root: &Path,
    spec_id: &str,
    bp_id: &str,
    task_id: &str,
    content: &str,
) -> Result<()> {
    let task_dir = project_root
        .join("forge/registry/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks");

    std::fs::create_dir_all(&task_dir)?;
    let path = task_dir.join(format!("{}.md", task_id));

    std::fs::write(path, content)
        .map_err(|e| anyhow::anyhow!("Error writing task definition: {}", e))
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

    // Verify dependency constraints for PENDING/PROPOSED -> READY (S0012 2.6)
    if (from_status == TaskStatus::Pending || from_status == TaskStatus::Proposed)
        && to_status == TaskStatus::Ready
    {
        let task = read_task(path)?;
        for dep_id in &task.depends_on {
            let dep_path = path.with_file_name(format!("{}.md", dep_id));

            // Actually, we need the correct global_id for the dependency.
            // gid is Sxxx-Byyy-Tzz.
            let parts: Vec<&str> = gid.split('-').collect();
            if parts.len() >= 2 {
                let dep_gid = format!("{}-{}-{}", parts[0], parts[1], dep_id);
                let dep_status = get_task_status(&dep_path, &dep_gid);
                if dep_status != TaskStatus::Completed && dep_status != TaskStatus::Deprecated {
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
            // If not in pulse, fallback to Manifest/File authority
            get_task_status(path, gid)
        });

        if current_status != from_status {
            // Re-insert context before failing
            ctx.status = Some(current_status);
            p.context = Some(ctx);
            return Err(anyhow::anyhow!(
                "STATUS_MISMATCH: Current status is {}, but expected {}",
                current_status,
                from_status
            ));
        }

        // HARDENING: Phase Integrity (S0015)
        // Ensure certain status transitions are only legal in appropriate pulse phases.
        // This prevents Foreman or other agents from bypassing the Auditor/Inspector.
        use crate::pure::task_machine::PulsePhase;
        if from_status != to_status && to_status == TaskStatus::Review
            && !matches!(
                ctx.phase,
                PulsePhase::Audit | PulsePhase::ReviewPending | PulsePhase::Review
            )
        {
            return Err(anyhow::anyhow!(
                "PHASE_VIOLATION: Transition to REVIEW requires pulse phase AUDIT or REVIEW_PENDING (current: {})",
                ctx.phase
            ));
        }
        if from_status != to_status && to_status == TaskStatus::Proposed && ctx.phase != PulsePhase::Review {
            return Err(anyhow::anyhow!(
                "PHASE_VIOLATION: Transition to PROPOSED requires pulse phase REVIEW (current: {})",
                ctx.phase
            ));
        }

        // Logic Enhancement: Reset transient failures and track rework cycles (S0012 2.3)
        if from_status == TaskStatus::Stuck && to_status == TaskStatus::Ready {
            ctx.failure_count = 0;
            ctx.rework_count += 1;
        }

        // Track rework for rejections (REVIEW -> READY, PROPOSED -> READY, etc.)
        if (from_status == TaskStatus::Review || from_status == TaskStatus::Proposed)
            && (to_status == TaskStatus::Ready || to_status == TaskStatus::Stuck)
        {
            ctx.rework_count += 1;
        }

        // Logic Enhancement: Reset all counters upon resurrection from DEAD-LETTER (S0012 2.3)
        if from_status == TaskStatus::DeadLetter
            && (to_status == TaskStatus::Proposed || to_status == TaskStatus::Pending)
        {
            ctx.failure_count = 0;
            ctx.rework_count = 0;
        }

        ctx.status = Some(to_status);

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

            // Commit manifest status transitions made by the Governor (RE-64)
            if role == Some(AgentRole::Governor) {
                let _ = crate::registry::manifest::commit_manifest(&manifest_path, gid, to_status);
            }
        }
    }

    Ok(())
}

pub fn read_task(path: &Path) -> Result<Task> {
    let content = std::fs::read_to_string(path)?;

    // Only support Markdown (S0012-B001-T09)
    let task_result = Task::from_markdown(&content);
    let mut task = match task_result {
        Ok(t) if !t.id.is_empty() || !t.title.is_empty() => t,
        _ => {
            return Err(anyhow::anyhow!(
                "Invalid task format at {:?}: Missing ID and Title",
                path
            ));
        }
    };

    // Infer specification and blueprint from path if missing
    if task.specification.is_empty() || task.blueprint.is_empty() {
        let mut current = path;
        let mut t_id = String::new();
        let mut b_id = String::new();
        let mut s_id = String::new();

        // Path: .../specifications/<S>/blueprints/<B>/tasks/<T>.md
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
    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let global_id = format!("{}-{}-{}", task.specification, task.blueprint, task.id);
        task.status = get_task_status(path, &global_id);

        // Truth Chain: Manifest is authoritative for metadata (S0012 2.4, T09)
        let manifest_path = root.join("forge/registry/manifest.json");
        if manifest_path.exists()
            && let Ok(manifest) =
                read_registry::<crate::registry::manifest::Manifest>(&manifest_path)
        {
            for spec in &manifest.specifications {
                if spec.id == task.specification {
                    for bp in &spec.blueprints {
                        if bp.id == task.blueprint {
                            for task_entry in &bp.tasks {
                                if task_entry.id == task.id {
                                    if task.depends_on.is_empty() {
                                        task.depends_on = task_entry.depends_on.clone();
                                    }
                                    if task.blocks.is_empty() {
                                        task.blocks = task_entry.blocks.clone();
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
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
                            // Manifest is authoritative for non-active states (RE-11, S0012 2.4).
                            // Active states (Pulse) are handled first and override this if they exist.
                            manifest_status = Some(task_entry.status);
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

    // Task File Fallback: Try reading status from file metadata (S0012)
    if let Ok(content) = std::fs::read_to_string(path)
        && let Some(start_pos) = content.find("<!--")
    {
        let metadata = &content[start_pos + 4..];
        if let Some(end_pos) = metadata.find("-->") {
            let json_str = metadata[..end_pos].trim();
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str)
                && let Some(status_str) = val.get("status").and_then(|v| v.as_str())
                && let Ok(status) = status_str.parse::<TaskStatus>()
            {
                return status;
            }
        }
    }

    // Final Fallback: If the file exists but no record in pulse or manifest, it is effectively PROPOSED (RE-11).
    if path.exists() {
        TaskStatus::Proposed
    } else {
        TaskStatus::Pending
    }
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
            let dep_path_md = parent.join(format!("{}.md", dep_id));
            if !dep_path_md.exists() {
                return Err(anyhow::anyhow!("DANGLING_REFERENCE: {}", dep_id));
            }
        }
    }

    // Write Task File (Markdown Only - S0012-B001-T09)
    let content = task.to_markdown();
    std::fs::write(path, content)?;

    // Update Manifest Ledger (T09)
    sync_task_to_manifest(path, task, true)?;

    Ok(())
}

fn sync_task_to_manifest(path: &Path, task: &Task, update_dependencies: bool) -> Result<()> {
    let mut task = task.clone();

    // Infer IDs from path if missing (T09)
    if task.specification.is_empty() || task.blueprint.is_empty() {
        let mut current = path;
        let mut b_id = String::new();
        let mut s_id = String::new();

        while let Some(parent) = current.parent() {
            if let Some(grandparent) = parent.parent() {
                if grandparent.ends_with("blueprints") {
                    b_id = parent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                } else if let Some(greatgrandparent) = grandparent.parent()
                    && greatgrandparent.ends_with("specifications")
                {
                    s_id = grandparent
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                }
            }
            current = parent;
        }

        if task.specification.is_empty() {
            task.specification = s_id;
        }
        if task.blueprint.is_empty() {
            task.blueprint = b_id;
        }
    }

    if let Some(root) = WorkspaceManager::find_forge_root_from(path) {
        let manifest_path = root.join("forge/registry/manifest.json");
        if manifest_path.exists() {
            let tx = AtomicTransaction::new(&manifest_path);
            tx.execute(|m: &mut crate::registry::manifest::Manifest| {
                for spec in &mut m.specifications {
                    if spec.id == task.specification {
                        for bp in &mut spec.blueprints {
                            if bp.id == task.blueprint {
                                for task_entry in &mut bp.tasks {
                                    if task_entry.id == task.id {
                                        if update_dependencies {
                                            task_entry.depends_on = task.depends_on.clone();
                                            task_entry.blocks = task.blocks.clone();
                                        }
                                        task_entry.title = task.title.clone();
                                        return Ok(());
                                    }
                                }

                                // If task entry doesn't exist, create it (e.g. new task)
                                bp.tasks.push(crate::registry::manifest::TaskEntry {
                                    id: task.id.clone(),
                                    title: task.title.clone(),
                                    status: task.status,
                                    depends_on: if update_dependencies {
                                        task.depends_on.clone()
                                    } else {
                                        vec![]
                                    },
                                    blocks: if update_dependencies {
                                        task.blocks.clone()
                                    } else {
                                        vec![]
                                    },
                                    ..Default::default()
                                });
                                return Ok(());
                            }
                        }
                    }
                }
                Ok(())
            })?;
        }
    }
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

    // Attempt to commit
    if let Some(repo_root) = WorkspaceManager::find_git_root_from(path) {
        let ws = WorkspaceManager::new(&repo_root);
        // We ignore errors here as per requirement: "gracefully skip commits... or when no changes are detected"
        let _ = ws.commit_file(path, &message);
    }
    Ok(())
}
