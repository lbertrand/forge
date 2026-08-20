use super::TaskContext;
use crate::commands::work::utils::timestamp;
use anyhow::Result;
use forge_core::industrial::merge::archival::perform_archival_sweep;
use forge_core::registry::{self, PulsePhase, TaskStatus};
use forge_core::workspace_manager::WorkspaceManager;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

pub(crate) fn cleanup_deprecated_tasks<W: Write>(
    root: &Path,
    writer: &mut W,
    all_tasks: &HashMap<String, TaskContext>,
    current_resolver_map: &HashMap<String, forge_core::pure::graph_solver::ResolverTask>,
) {
    for (global_id, resolver_task) in current_resolver_map {
        if resolver_task.status == TaskStatus::Deprecated {
            let workspace_path = root.join("forge/_runtime/workspaces").join(global_id);
            let task_runtime_dir = root.join("forge/_runtime/tasks").join(global_id);

            if workspace_path.exists() || task_runtime_dir.exists() {
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Cleaning up DEPRECATED task...",
                    timestamp(),
                    global_id
                );

                let mut archived_path = None;
                if let Some(ctx) = all_tasks.get(global_id) {
                    match perform_archival_sweep(root, &ctx.task, global_id) {
                        Ok(Some(path)) => archived_path = Some(path),
                        Ok(None) => {}
                        Err(e) => {
                            let _ = writeln!(
                                writer,
                                "[{}] [GOVERNOR] [{}] Warning: Archival sweep failed: {}",
                                timestamp(),
                                global_id,
                                e
                            );
                        }
                    }
                }

                if workspace_path.exists() {
                    let ws_manager = WorkspaceManager::new(root);
                    if let Err(e) = ws_manager.remove_worktree(&workspace_path) {
                        let _ = writeln!(
                            writer,
                            "[{}] [GOVERNOR] [{}] Warning: Failed to remove worktree: {}",
                            timestamp(),
                            global_id,
                            e
                        );
                    }

                    // Best-effort: remove_worktree already deletes the branch it
                    // found checked out, so this only matters for a detached HEAD.
                    let branch_name = format!("task/{}", global_id);
                    let _ = ws_manager.delete_branch(&branch_name);
                }

                if let Some(archive_base) = archived_path {
                    let ws_manager = WorkspaceManager::new(root);
                    let commit_msg = format!(
                        "chore({}): archive task logs and pulse state (deprecated)",
                        global_id
                    );
                    let _ = ws_manager.commit_file(&archive_base, &commit_msg);
                }
            }
        }
    }
}

/// RE-64: Active State Reconciliation.
/// Synchronizes the manifest status with the pulse state status for all tasks.
/// This acts as a self-healing mechanism for state discrepancies that could cause infinite loops.
pub(crate) fn reconcile_registry_state<W: Write>(
    _root: &Path,
    manifest: &registry::Manifest,
    all_tasks: &HashMap<String, TaskContext>,
    writer: &mut W,
) -> Result<bool> {
    let mut changed = false;

    for spec in &manifest.specifications {
        for bp in &spec.blueprints {
            for task_entry in &bp.tasks {
                let global_id = format!("{}-{}-{}", spec.id, bp.id, task_entry.id);

                // Skip terminal states for basic reconciliation
                if task_entry.status.is_terminal() {
                    continue;
                }

                let pulse_status = task_entry.computed_status;
                let pulse_phase = task_entry.computed_phase;

                // 1. Status Reconciliation: Sync Manifest Ledger to Pulse Reality
                if pulse_status != task_entry.status {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] RECONCILIATION: Syncing manifest status ({} -> {}) with pulse state.",
                        timestamp(),
                        global_id,
                        task_entry.status,
                        pulse_status
                    );

                    if let Some(task_ctx) = all_tasks.get(&global_id) {
                        registry::transition_task(
                            &task_ctx.path,
                            pulse_status,
                            pulse_status,
                            Some(registry::AgentRole::Governor),
                            Some(&global_id),
                            None,
                        )?;
                        changed = true;
                    }
                }

                // 2. Phase Reconciliation: Repair incompatible pulse phases for active statuses
                let target_phase = match pulse_status {
                    TaskStatus::Review => {
                        if !matches!(
                            pulse_phase,
                            PulsePhase::ReviewPending | PulsePhase::Review | PulsePhase::Proposed
                        ) {
                            Some(PulsePhase::ReviewPending)
                        } else {
                            None
                        }
                    }
                    TaskStatus::Proposed => {
                        if pulse_phase != PulsePhase::Proposed {
                            Some(PulsePhase::Proposed)
                        } else {
                            None
                        }
                    }
                    TaskStatus::Ready | TaskStatus::InProgress => {
                        if matches!(pulse_phase, PulsePhase::Review | PulsePhase::Proposed) {
                            Some(PulsePhase::ReworkRequired)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };

                if let Some(target) = target_phase {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] RECONCILIATION: Repairing pulse phase ({} -> {}) for status {}.",
                        timestamp(),
                        global_id,
                        pulse_phase,
                        target,
                        pulse_status
                    );

                    if let Some(task_ctx) = all_tasks.get(&global_id) {
                        registry::transition_task(
                            &task_ctx.path,
                            pulse_status,
                            pulse_status,
                            Some(registry::AgentRole::Governor),
                            Some(&global_id),
                            Some(target),
                        )?;
                        changed = true;
                    }
                }
            }
        }
    }

    Ok(changed)
}
