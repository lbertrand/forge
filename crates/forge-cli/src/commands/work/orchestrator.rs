mod dispatcher;
mod escalation;
mod promoter;
mod reconciliation;
#[cfg(test)]
pub mod tests;

use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, SandboxedExecutor, WorkerResult};
use anyhow::{Result, anyhow};
use dispatcher::Dispatcher;
use forge_core::registry::{self, TaskStatus};
use promoter::Promoter;
use reconciliation::{cleanup_deprecated_tasks, reconcile_registry_state};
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
    let root = forge_core::workspace_manager::WorkspaceManager::find_forge_root_from(&cwd)
        .unwrap_or_else(|| cwd.clone());
    let runtime_dir = root.join("forge/_runtime");
    let provider = crate::commands::work::worker::executor::CLIProvider::discover_from_root(&root);
    let quota_provider = forge_core::pure::model_resolution::CLIModelQuotaProvider;
    let _ = forge_core::pure::model_resolution::resolve_or_reclassify_matrix(
        &runtime_dir,
        provider.bin_path(),
        &quota_provider,
    );

    if let Some(cache) =
        forge_core::pure::model_resolution::quota::QuotaCache::read_from_file(&runtime_dir)
        && forge_core::pure::model_resolution::quota::are_all_quotas_exhausted(&cache.quotas)
    {
        let reset_str = cache
            .next_earliest_reset
            .map(|e| e.to_string())
            .or_else(|| {
                cache
                    .quotas
                    .iter()
                    .filter_map(|q| q.reset_time.clone())
                    .min()
            })
            .unwrap_or_else(|| "unknown".to_string());
        writeln!(
            writer,
            "[{}] [GOVERNOR] All model quota categories are exhausted (0% remaining). Earliest reset timestamp: {}. Halting cleanly.",
            timestamp(),
            reset_str
        )?;
        return Ok(());
    }

    run_with_writer_ext(
        &SandboxedExecutor,
        &forge_core::launcher::RealFurnaceLauncher,
        cwd,
        writer,
        std::io::stdin(),
        shutdown_rx,
    )
    .await
}

/// Test entry point: runs the orchestrator without launching a real furnace.
#[cfg(any(test, feature = "test-support"))]
pub async fn run_with_writer_inner<
    E: AgentExecutor,
    W: Write + Send + 'static,
    R: std::io::Read + Send,
>(
    executor: &E,
    cwd: PathBuf,
    writer: &mut W,
    reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    run_with_writer_ext(
        executor,
        &forge_core::launcher::NoopFurnaceLauncher,
        cwd,
        writer,
        reader,
        shutdown_rx,
    )
    .await
}

pub async fn run_with_writer_ext<
    E: AgentExecutor,
    F: forge_core::launcher::FurnaceLauncher,
    W: Write + Send + 'static,
    R: std::io::Read + Send,
>(
    executor: &E,
    furnace_launcher: &F,
    cwd: PathBuf,
    writer: &mut W,
    reader: R,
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

    // Ensure the furnace daemon is running via injected launcher
    furnace_launcher.ensure_running(&root).await?;

    check_registry_consistency(&root, writer)?;

    let manifest = registry::read_manifest(&manifest_path, None)?;
    let retention_days = manifest.config.effective_archive_retention_days();
    if let Err(e) = forge_core::audit::AuditLog::prune_archives(&root, retention_days) {
        let _ = writeln!(
            writer,
            "[{}] [GOVERNOR] [SYSTEM] Warning: Failed to prune expired archives: {}",
            timestamp(),
            e
        );
    }
    let all_tasks = build_task_context_map(&root, &manifest);
    let mut last_task_id: Option<String> = None;
    let mut reader = std::io::BufReader::new(reader);

    loop {
        if *shutdown_rx.borrow() {
            return Ok(());
        }

        let runtime_dir = root.join("forge/_runtime");
        if let Some(cache) =
            forge_core::pure::model_resolution::quota::QuotaCache::read_from_file(&runtime_dir)
            && forge_core::pure::model_resolution::quota::are_all_quotas_exhausted(&cache.quotas)
        {
            let reset_str = cache
                .next_earliest_reset
                .map(|e| e.to_string())
                .or_else(|| {
                    cache
                        .quotas
                        .iter()
                        .filter_map(|q| q.reset_time.clone())
                        .min()
                })
                .unwrap_or_else(|| "unknown".to_string());
            writeln!(
                writer,
                "[{}] [GOVERNOR] All model quota categories are exhausted (0% remaining). Earliest reset timestamp: {}. Halting cleanly.",
                timestamp(),
                reset_str
            )?;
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
            let is_proposed =
                current_task.is_some_and(|t| t.task.status == registry::TaskStatus::Proposed);
            let is_approved =
                current_task.is_some_and(|t| t.task.status == registry::TaskStatus::Approved);

            if is_proposed || is_approved || result != WorkerResult::Success {
                // RE-36: Proposed tasks and Approved (Integration) tasks are lifecycle boundaries.
                // Always clear last_task_id to ensure we prompt before starting any subsequent task.
                last_task_id = None;
            } else {
                last_task_id = global_id;
            }

            match result {
                WorkerResult::UserDeclined | WorkerResult::Shutdown | WorkerResult::Blocked => {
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
            let _ = writeln!(writer, "  ⚠ {inc}");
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
            let _ = writeln!(writer, "  ⚠ {warning}");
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
                let path = tasks_dir.join(format!("{task_id}.md"));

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

async fn check_escalations<E: AgentExecutor, W: Write, R: std::io::BufRead + Send>(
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
            let Some(ctx) = all_tasks.get(global_id) else {
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight.",
                    timestamp(),
                    global_id
                );
                continue;
            };
            let Ok(task) = registry::read_task(&ctx.path) else {
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Warning: Task file disappeared or is unreadable after pre-flight.",
                    timestamp(),
                    global_id
                );
                continue;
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
            let Some(ctx) = all_tasks.get(global_id) else {
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight.",
                    timestamp(),
                    global_id
                );
                continue;
            };
            let Ok(task) = registry::read_task(&ctx.path) else {
                let _ = writeln!(
                    writer,
                    "[{}] [GOVERNOR] [{}] Warning: Task file disappeared or is unreadable after pre-flight.",
                    timestamp(),
                    global_id
                );
                continue;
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
