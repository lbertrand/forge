mod dispatcher;
mod escalation;
mod promoter;
#[cfg(test)]
pub mod tests;

use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, RealExecutor, SandboxedExecutor, WorkerResult};
use anyhow::{Result, anyhow};
use dispatcher::Dispatcher;
use forge_core::industrial::merge::archival::perform_archival_sweep;
use forge_core::registry::{self, PulsePhase, TaskStatus};
use forge_core::workspace_manager::WorkspaceManager;
use promoter::Promoter;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

pub(crate) struct TaskContext {
    pub(crate) task: registry::Task,
    pub(crate) path: PathBuf,
    pub(crate) specification_id: String,
}

pub async fn run_with_writer<W: Write + Send + 'static>(
    cwd: PathBuf,
    writer: &mut W,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    run_with_writer_inner(
        &SandboxedExecutor,
        cwd,
        writer,
        std::io::stdin(),
        shutdown_rx,
    )
    .await
}

pub async fn run_with_writer_inner<
    E: AgentExecutor,
    W: Write + Send + 'static,
    R: std::io::Read + Send,
>(
    executor: &E,
    cwd: PathBuf,
    writer: &mut W,
    mut reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    if *shutdown_rx.borrow() {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Shutdown requested by user. Exiting.",
            timestamp()
        );
        return Ok(());
    }

    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let manifest_path = root.join("forge/registry/manifest.json");

    if !manifest_path.exists() {
        return Err(anyhow!(
            "Manifest not found in forge/registry/. Run 'forge init' first."
        ));
    }

    // Ensure the furnace is running in production environment
    if !RealExecutor::is_test_context() {
        forge_core::launcher::ensure_furnace_running_in_dir(&root).await?;
    }

    check_registry_consistency(&root, writer)?;

    let manifest = registry::read_manifest(&manifest_path, None)?;
    let all_tasks = build_task_context_map(&root, &manifest);
    let mut last_task_id: Option<String> = None;

    loop {
        if *shutdown_rx.borrow() {
            return Ok(());
        }

        let mut current_manifest = registry::read_manifest(&manifest_path, None)?;
        let mut current_resolver_map = current_manifest.to_resolver_map();

        if reconcile_registry_state(&root, &current_manifest, &all_tasks, writer)? {
            current_manifest = registry::read_manifest(&manifest_path, None)?;
            current_resolver_map = current_manifest.to_resolver_map();
        }

        Promoter::detect_deadlocks(&current_resolver_map)?;

        cleanup_deprecated_tasks(&root, writer, &all_tasks, &current_resolver_map);

        if Promoter::promote_tasks(writer, &all_tasks, &current_resolver_map)? > 0 {
            current_manifest = registry::read_manifest(&manifest_path, None)?;
            current_resolver_map = current_manifest.to_resolver_map();
        }

        if let Some(result) = check_escalations(
            executor,
            &root,
            writer,
            &mut reader,
            shutdown_rx.clone(),
            &all_tasks,
            &current_resolver_map,
        )
        .await?
        {
            // After an escalation, reset last_task_id to ensure we re-prompt for the next action
            last_task_id = None;

            match result {
                WorkerResult::Success | WorkerResult::SoftFailure => continue,
                _ => return Ok(()),
            }
        }

        let mut dispatcher =
            Dispatcher::new(executor, &root, writer, &mut reader, shutdown_rx.clone());
        if let Some((global_id, result)) = dispatcher
            .dispatch(
                &current_manifest,
                &all_tasks,
                &current_resolver_map,
                last_task_id.as_deref(),
            )
            .await?
        {
            let current_task = all_tasks.get(global_id.as_ref().unwrap_or(&String::new()));
            let is_proposed = current_task
                .map(|t| t.task.status == registry::TaskStatus::Proposed)
                .unwrap_or(false);

            if is_proposed {
                // RE-36: Proposed tasks are HITL gates. Always clear last_task_id to ensure
                // we prompt before starting any subsequent phase (Integration or Rework).
                last_task_id = None;
            } else {
                last_task_id = global_id;
            }

            match result {
                WorkerResult::UserDeclined
                | WorkerResult::Shutdown
                | WorkerResult::Blocked
                | WorkerResult::HardFailure => {
                    return Ok(());
                }
                WorkerResult::Success | WorkerResult::SoftFailure => continue,
            }
        }

        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] No READY, REVIEW, APPROVED, or PROPOSED tasks found. Facility IDLE.",
            timestamp()
        );

        break;
    }

    Ok(())
}

fn check_registry_consistency<W: Write>(root: &std::path::Path, writer: &mut W) -> Result<()> {
    let sync_tool = forge_core::sync::SyncTool::new(root);
    let sync_report = sync_tool.sync()?;
    if !sync_report.inconsistencies.is_empty() {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [ERROR] Registry inconsistencies detected. Aborting.",
            timestamp()
        );
        for inc in &sync_report.inconsistencies {
            let _ = writeln!(writer, "  ⚠ {}", inc);
        }
        return Err(anyhow!("Registry inconsistency audit failed."));
    }

    if !sync_report.ears_warnings.is_empty() {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [WARNING] EARS syntax warnings detected.",
            timestamp()
        );
        for warning in &sync_report.ears_warnings {
            let _ = writeln!(writer, "  ⚠ {}", warning);
        }
    }
    Ok(())
}

fn build_task_context_map(
    root: &std::path::Path,
    manifest: &registry::Manifest,
) -> HashMap<String, TaskContext> {
    let mut all_tasks = HashMap::new();

    for spec in &manifest.specifications {
        let spec_dir = root.join("forge/registry/specifications").join(&spec.id);

        for bp_entry in &spec.blueprints {
            let bp_dir = spec_dir.join("blueprints").join(&bp_entry.id);
            let tasks_dir = bp_dir.join("tasks");

            if !tasks_dir.is_dir() {
                continue;
            }

            for task_entry in &bp_entry.tasks {
                let task_id = &task_entry.id;
                let path = tasks_dir.join(format!("{}.md", task_id));

                if path.is_file()
                    && let Ok(task) = registry::read_task(&path)
                {
                    let global_id = format!("{}-{}-{}", spec.id, bp_entry.id, task_id);

                    all_tasks.insert(
                        global_id.clone(),
                        TaskContext {
                            task,
                            path,
                            specification_id: spec.id.clone(),
                        },
                    );
                }
            }
        }
    }
    all_tasks
}

fn cleanup_deprecated_tasks<W: Write>(
    root: &std::path::Path,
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

                    let branch_name = format!("task/{}", global_id);
                    let _ = std::process::Command::new("git")
                        .arg("-C")
                        .arg(root)
                        .args(["branch", "-D", &branch_name])
                        .output();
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

async fn check_escalations<E: AgentExecutor, W: Write, R: std::io::Read + Send>(
    executor: &E,
    root: &std::path::Path,
    writer: &mut W,
    reader: &mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
    all_tasks: &HashMap<String, TaskContext>,
    current_resolver_map: &HashMap<String, forge_core::pure::graph_solver::ResolverTask>,
) -> Result<Option<WorkerResult>> {
    for (global_id, resolver_task) in current_resolver_map {
        if resolver_task.status == TaskStatus::DeadLetter {
            let ctx = match all_tasks.get(global_id) {
                Some(ctx) => ctx,
                None => {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight.",
                        timestamp(),
                        global_id
                    );
                    continue;
                }
            };
            let task = match registry::read_task(&ctx.path) {
                Ok(t) => t,
                Err(e) => {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared or is unreadable after pre-flight: {}",
                        timestamp(),
                        global_id,
                        e
                    );
                    continue;
                }
            };

            return Ok(Some(
                escalation::escalate_dead_letter(
                    executor,
                    root,
                    &task,
                    &ctx.specification_id,
                    writer,
                    reader,
                    shutdown_rx.clone(),
                )
                .await?,
            ));
        }

        if resolver_task.status == TaskStatus::Stuck {
            let ctx = match all_tasks.get(global_id) {
                Some(ctx) => ctx,
                None => {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight.",
                        timestamp(),
                        global_id
                    );
                    continue;
                }
            };
            let task = match registry::read_task(&ctx.path) {
                Ok(t) => t,
                Err(e) => {
                    let _ = writeln!(
                        writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared or is unreadable after pre-flight: {}",
                        timestamp(),
                        global_id,
                        e
                    );
                    continue;
                }
            };

            return Ok(Some(
                escalation::escalate_stuck_task(
                    executor,
                    root,
                    &task,
                    &ctx.specification_id,
                    writer,
                    reader,
                    shutdown_rx.clone(),
                )
                .await?,
            ));
        }
    }
    Ok(None)
}

/// RE-64: Active State Reconciliation.
/// Synchronizes the manifest status with the pulse state status for all tasks.
/// This acts as a self-healing mechanism for state discrepancies that could cause infinite loops.
fn reconcile_registry_state<W: Write>(
    _root: &std::path::Path,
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
                        if matches!(
                            pulse_phase,
                            PulsePhase::ReviewPending | PulsePhase::Review | PulsePhase::Proposed
                        ) {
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
