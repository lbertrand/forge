use crate::pure::task_machine::{AgentRole, PulsePhase, TaskStatus};
use crate::registry::pulse::TaskPulse;
use crate::registry::task::errors::TransitionError;
use crate::registry::task::io::read_task;
use crate::transaction::AtomicTransaction;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use std::path::Path;

pub fn transition_task(
    path: &Path,
    from_status: TaskStatus,
    to_status: TaskStatus,
    role: Option<AgentRole>,
    global_id: Option<&str>,
    to_phase: Option<PulsePhase>,
) -> Result<()> {
    use crate::pure::task_machine::TaskMachine;

    if !TaskMachine::is_transition_legal(from_status, to_status, role) {
        return Err(TransitionError::NotAllowed.into());
    }

    if !path.exists() {
        return Err(TransitionError::TaskFileMissing {
            path: path.to_path_buf(),
        }
        .into());
    }

    let Some(gid) = global_id else {
        return Err(TransitionError::MissingGlobalId.into());
    };

    // Verify dependency constraints for PENDING/PROPOSED -> READY (S0012 2.6)
    if (from_status == TaskStatus::Pending || from_status == TaskStatus::Proposed)
        && to_status == TaskStatus::Ready
    {
        let task = read_task(path)?;
        for dep_id in &task.depends_on {
            let dep_path = path.with_file_name(format!("{dep_id}.md"));

            let mut parts = gid.split('-');
            if let (Some(spec_id), Some(bp_id)) = (parts.next(), parts.next()) {
                let dep_gid = format!("{spec_id}-{bp_id}-{dep_id}");
                let dep_status = get_task_status(&dep_path, &dep_gid);
                if dep_status != TaskStatus::Completed && dep_status != TaskStatus::Deprecated {
                    return Err(TransitionError::DependencyIncomplete {
                        dependency: dep_id.clone(),
                        status: dep_status,
                    }
                    .into());
                }
            }
        }
    }

    let Some(forge_root) = WorkspaceManager::find_forge_root_from(path) else {
        return Err(TransitionError::ForgeRootNotFound {
            path: path.to_path_buf(),
        }
        .into());
    };

    // RE-56: Hygiene Gate. Prevent transition to PROPOSED if there are uncommitted changes.
    // This ensures only fully versioned code can reach Director/Integrator.
    // The Governor bypasses this check for reconciliation.
    if to_status == TaskStatus::Proposed && !matches!(role, Some(AgentRole::Governor)) {
        let workspace_path = forge_root.join("forge/_runtime/workspaces").join(gid);
        if workspace_path.exists() && workspace_path.join(".git").exists() {
            use crate::workspace::sanitization::Sanitizer;
            if !Sanitizer::is_path_sanitary(&workspace_path)? {
                return Err(TransitionError::HygieneViolation {
                    global_id: gid.to_string(),
                }
                .into());
            }
        }
    }

    // Task definition itself is immutable (RE-21, RE-29).
    // We only update the status in the pulse state.
    let pulse_dir = forge_root.join("forge/_runtime/tasks").join(gid);
    let archive_dir = forge_root.join("forge/_runtime/archives").join(gid);

    let pulse_path = if pulse_dir.join("pulse.json").exists() {
        pulse_dir.join("pulse.json")
    } else if archive_dir.join("pulse.json").exists() {
        archive_dir.join("pulse.json")
    } else {
        pulse_dir.join("pulse.json")
    };

    let _ = std::fs::create_dir_all(pulse_path.parent().unwrap());

    let tx = AtomicTransaction::new(&pulse_path);
    tx.execute(|p: &mut TaskPulse| {
        let mut ctx = p.context.take().unwrap_or_default();
        let current_status = ctx.status.unwrap_or_else(|| {
            get_task_status(path, gid)
        });
        let original_phase = ctx.phase;

        if current_status != from_status {
            ctx.status = Some(current_status);
            p.context = Some(ctx);
            return Err(anyhow::anyhow!(
                "STATUS_MISMATCH: Current status is {current_status}, but expected {from_status}"
            ));
        }

        // Atomic Phase Transition (S0015 Enhancement)
        use crate::pure::task_machine::PulsePhase;
        if let Some(target_phase) = to_phase {
            use crate::pure::task_machine::PulseMachine;
            if !PulseMachine::is_phase_transition_legal(original_phase, target_phase, role) {
                return Err(anyhow::anyhow!(
                    "INVALID_PHASE_TRANSITION: {original_phase} -> {target_phase} by {role:?}"
                ));
            }
            ctx.phase = target_phase;
        } else {
            // Atomic default synchronization between macro TaskStatus and micro PulsePhase
            match to_status {
                TaskStatus::InProgress
                    if original_phase == PulsePhase::Idle
                        || original_phase == PulsePhase::ReworkRequired =>
                {
                    ctx.phase = PulsePhase::Implementation;
                }
                TaskStatus::Review
                    if original_phase == PulsePhase::ReviewPending
                        || original_phase == PulsePhase::Review =>
                {
                    ctx.phase = PulsePhase::Review;
                }
                TaskStatus::Proposed if original_phase == PulsePhase::Review => {
                    ctx.phase = PulsePhase::Proposed;
                }
                TaskStatus::Ready if original_phase == PulsePhase::Review => {
                    ctx.phase = PulsePhase::ReworkRequired;
                }
                TaskStatus::Ready
                    if from_status == TaskStatus::Stuck || from_status == TaskStatus::DeadLetter =>
                {
                    ctx.phase = PulsePhase::Idle;
                }
                TaskStatus::InProgress
                    if from_status == TaskStatus::Stuck || from_status == TaskStatus::DeadLetter =>
                {
                    ctx.phase = PulsePhase::Implementation;
                }
                TaskStatus::Completed | TaskStatus::Deprecated | TaskStatus::DeadLetter => {
                    ctx.phase = PulsePhase::Idle;
                }
                _ => {}
            }
        }

        // HARDENING: Phase Integrity (S0015)
        // RE-64: The Governor bypasses these checks for reconciliation and recovery.
        if !matches!(role, Some(AgentRole::Governor)) {
            if from_status == TaskStatus::Ready
                && to_status == TaskStatus::InProgress
                && !matches!(
                    original_phase,
                    PulsePhase::Idle | PulsePhase::ReworkRequired
                )
            {
                return Err(anyhow::anyhow!(
                    "PHASE_VIOLATION: Transition from READY to IN_PROGRESS requires pulse phase IDLE or REWORK_REQUIRED (current: {original_phase})"
                ));
            }
            if to_status == TaskStatus::Review
                && !matches!(
                    original_phase,
                    PulsePhase::ReviewPending | PulsePhase::Review
                )
            {
                return Err(anyhow::anyhow!(
                    "PHASE_VIOLATION: Transition to REVIEW requires pulse phase REVIEW_PENDING or REVIEW (current: {original_phase})"
                ));
            }
            if to_status == TaskStatus::Proposed && original_phase != PulsePhase::Review {
                return Err(anyhow::anyhow!(
                    "PHASE_VIOLATION: Transition to PROPOSED requires pulse phase REVIEW (current: {original_phase})"
                ));
            }
        }

        // Logic Enhancement: Reset transient failures and track rework cycles (S0012 2.3)
        if from_status == TaskStatus::Stuck {
            ctx.failure_count = 0;
            if to_status == TaskStatus::Ready
                || to_status == TaskStatus::InProgress
                || to_status == TaskStatus::Review
            {
                ctx.rework_count += 1;
            }
        }

        // Track rework for rejections (REVIEW -> READY, PROPOSED -> READY, etc.)
        if (from_status == TaskStatus::Review || from_status == TaskStatus::Proposed)
            && (to_status == TaskStatus::Ready || to_status == TaskStatus::Stuck)
        {
            ctx.rework_count += 1;
        }

        // Logic Enhancement: Reset all counters upon resurrection from DEAD-LETTER (S0012 2.3)
        if from_status == TaskStatus::DeadLetter {
            ctx.failure_count = 0;
            ctx.rework_count = 0;
        }

        ctx.status = Some(to_status);

        // RE-11: Pulse Optimization (Stop Clutter)
        let is_resting_state = matches!(
            to_status,
            TaskStatus::Pending | TaskStatus::Ready
        );
        let has_no_transient_state = ctx.failure_count == 0 && ctx.rework_count == 0 && ctx.extra.is_empty();

        if is_resting_state && has_no_transient_state {
            p.context = None;
        } else {
            p.context = Some(ctx);
        }
        Ok(())
    })?;

    // Also update the manifest (Durable Authority) (S0012-B001-T11)
    let manifest_path = forge_root.join("forge/registry/manifest.json");
    if manifest_path.exists() {
        let tx = AtomicTransaction::new(&manifest_path);
        let mut parts = gid.split('-');
        if let (Some(spec_id), Some(bp_id), Some(t_id)) = (parts.next(), parts.next(), parts.next())
        {
            tx.execute(|m: &mut crate::registry::manifest::Manifest| {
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
            })?;

            // Commit manifest status transitions made by authorized roles (RE-64, RE-67)
            if matches!(
                role,
                Some(
                    AgentRole::Governor
                        | AgentRole::Foreman
                        | AgentRole::Chief
                        | AgentRole::Planner
                        | AgentRole::Integrator
                )
            ) {
                let _ = crate::registry::manifest::commit_manifest(&manifest_path, gid, to_status);
            }
        }
    }

    // RE-11: Cleanup redundant pulse artifacts (Stop Clutter)
    if let Ok(pulse) = TaskPulse::read(&forge_root, gid) {
        let is_clean = pulse.context.is_none() && pulse.extra.is_empty();
        if is_clean {
            let status = get_task_status(path, gid);
            if status == to_status && matches!(status, TaskStatus::Pending | TaskStatus::Ready) {
                let _ = TaskPulse::delete(&forge_root, gid);
                let pulse_dir = forge_root.join("forge/_runtime/tasks").join(gid);
                if pulse_dir.exists() && std::fs::read_dir(&pulse_dir)?.next().is_none() {
                    let _ = std::fs::remove_dir(pulse_dir);
                }
            }
        }
    }

    Ok(())
}

pub fn get_task_status(path: &Path, global_id: &str) -> TaskStatus {
    get_task_status_ext(path, global_id, None)
}

pub fn get_task_status_and_phase_ext(
    path: &Path,
    global_id: &str,
    manifest: Option<&crate::registry::manifest::Manifest>,
) -> (TaskStatus, crate::pure::task_machine::PulsePhase) {
    let forge_root = WorkspaceManager::find_forge_root_from(path);
    let mut manifest_status = None;
    if let Some(m) = manifest {
        let mut parts = global_id.split('-');
        if let (Some(spec_id), Some(bp_id), Some(t_id)) = (parts.next(), parts.next(), parts.next())
        {
            for spec in &m.specifications {
                if spec.id == spec_id {
                    for bp in &spec.blueprints {
                        if bp.id == bp_id {
                            for task_entry in &bp.tasks {
                                if task_entry.id == t_id {
                                    manifest_status = Some(task_entry.status);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if let Some(ref root) = forge_root {
        let manifest_path = root.join("forge/registry/manifest.json");
        if let Ok(m) =
            crate::registry::manifest::read_manifest_ext(&manifest_path, Some(global_id), false)
        {
            for spec in &m.specifications {
                for bp in &spec.blueprints {
                    for task_entry in &bp.tasks {
                        let gid = format!("{}-{}-{}", spec.id, bp.id, task_entry.id);
                        if gid == global_id {
                            manifest_status = Some(task_entry.status);
                            break;
                        }
                    }
                }
            }
        }
    }

    let pulse = if let Some(ref root) = forge_root {
        let pulse_dir = root.join("forge/_runtime/tasks").join(global_id);
        if pulse_dir.exists() {
            TaskPulse::read(root, global_id).ok()
        } else {
            None
        }
    } else {
        None
    };

    let pulse_status = pulse
        .as_ref()
        .and_then(|p| p.context.as_ref())
        .and_then(|ctx| ctx.status);
    let pulse_phase = pulse
        .as_ref()
        .and_then(|p| p.context.as_ref())
        .map(|ctx| ctx.phase)
        .unwrap_or_default();

    let computed_status = if let Some(ps) = pulse_status
        && ps != TaskStatus::Pending
    {
        ps
    } else if let Some(status) = manifest_status {
        status
    } else {
        TaskStatus::Pending
    };

    (computed_status, pulse_phase)
}

pub fn get_task_status_ext(
    path: &Path,
    global_id: &str,
    manifest: Option<&crate::registry::manifest::Manifest>,
) -> TaskStatus {
    get_task_status_and_phase_ext(path, global_id, manifest).0
}

pub fn get_task_phase(path: &Path, global_id: &str) -> crate::pure::task_machine::PulsePhase {
    get_task_status_and_phase_ext(path, global_id, None).1
}

pub fn commit_task_promotion(
    path: &Path,
    task_id: &str,
    status: TaskStatus,
    global_id: Option<&str>,
) -> Result<()> {
    let id_for_commit = global_id.unwrap_or(task_id);
    let message = format!("docs({id_for_commit}): promote to {status}");

    if let Some(repo_root) = WorkspaceManager::find_git_root_from(path) {
        let ws = WorkspaceManager::new(&repo_root);
        let _ = ws.commit_file(path, &message);
    }
    Ok(())
}
