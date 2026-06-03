use crate::commands::work::orchestrator::TaskContext;
use crate::commands::work::worker::{
    AgentExecutor, TaskPulsePaths, WorkerResult, process_approved_task_inner,
    process_proposed_task_inner, process_ready_task_inner, process_review_task_inner,
};
use anyhow::Result;
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, TaskStatus};
use std::collections::HashMap;
use std::future::Future;
use std::io::{Read, Write};
use std::path::Path;
use std::pin::Pin;

pub struct Dispatcher<'a, E: AgentExecutor, W: Write, R: Read + Send> {
    executor: &'a E,
    root: &'a Path,
    writer: &'a mut W,
    reader: &'a mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
}

impl<'a, E: AgentExecutor, W: Write + Send + 'static, R: Read + Send> Dispatcher<'a, E, W, R> {
    pub fn new(
        executor: &'a E,
        root: &'a Path,
        writer: &'a mut W,
        reader: &'a mut R,
        shutdown_rx: tokio::sync::watch::Receiver<bool>,
    ) -> Self {
        Self {
            executor,
            root,
            writer,
            reader,
            shutdown_rx,
        }
    }

    fn get_sorted_task_ids(
        &self,
        manifest: &registry::Manifest,
        current_resolver_map: &HashMap<String, forge_core::pure::graph_solver::ResolverTask>,
        status_filter: impl Fn(TaskStatus) -> bool,
    ) -> Vec<String> {
        let ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| status_filter(t.status))
            .map(|(global_id, _)| global_id.clone())
            .collect();

        DependencyResolver::sort_tasks_for_execution_with_schedule(
            &ids,
            current_resolver_map,
            &manifest.production_schedule,
        )
    }

    pub async fn dispatch(
        &mut self,
        manifest: &registry::Manifest,
        all_tasks: &HashMap<String, TaskContext>,
        current_resolver_map: &HashMap<String, forge_core::pure::graph_solver::ResolverTask>,
        last_task_id: Option<&str>,
    ) -> Result<Option<(Option<String>, WorkerResult)>> {
        if *self.shutdown_rx.borrow() {
            return Ok(Some((None, WorkerResult::Shutdown)));
        }

        // 1. Prioritize PROPOSED tasks (HITL Approval)
        let proposed_tasks_sorted = self.get_sorted_task_ids(manifest, current_resolver_map, |s| {
            s == TaskStatus::Proposed
        });
        for global_id in &proposed_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    warn_missing_task(self.writer, global_id, &ctx.path)?;
                    continue;
                }
                let workspace_path = self.root.join("forge/_runtime/workspaces").join(global_id);
                let paths = TaskPulsePaths {
                    cwd: self.root,
                    task_id: &ctx.task.id,
                    global_id,
                    task_path: &ctx.path,
                    workspace_path: &workspace_path,
                };

                let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
                let res = process_proposed_task_inner(paths, &tx_p, self.writer, &mut *self.reader);

                // Drain any messages
                drop(tx_p);
                while let Ok(msg) = rx_p.try_recv() {
                    writeln!(self.writer, "{}", msg)?;
                }

                return match res {
                    Ok(r) => Ok(Some((Some(global_id.clone()), r))),
                    Err(e) => Err(e),
                };
            }
        }

        // 2. Process highest priority APPROVED task (Integration)
        let approved_tasks_sorted = self.get_sorted_task_ids(manifest, current_resolver_map, |s| {
            s == TaskStatus::Approved
        });
        for global_id in &approved_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    warn_missing_task(self.writer, global_id, &ctx.path)?;
                    continue;
                }
                let (tx_p, rx_p) = tokio::sync::mpsc::unbounded_channel();
                let process_fut = Box::pin(process_approved_task_inner(
                    self.executor,
                    self.root.to_path_buf(),
                    ctx.task.clone(),
                    ctx.path.clone(),
                    ctx.task.specification.clone(),
                    tx_p.clone(),
                    &mut *self.reader,
                    self.shutdown_rx.clone(),
                ));

                let result = execute_task_with_select(
                    self.writer,
                    &mut self.shutdown_rx,
                    global_id,
                    &ctx.path,
                    process_fut,
                    rx_p,
                    tx_p,
                )
                .await?;

                if result == WorkerResult::Blocked {
                    continue;
                }

                return Ok(Some((Some(global_id.clone()), result)));
            }
        }

        // 3. Process highest priority REVIEW task
        let review_tasks_sorted =
            self.get_sorted_task_ids(manifest, current_resolver_map, |s| s == TaskStatus::Review);
        for global_id in &review_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    warn_missing_task(self.writer, global_id, &ctx.path)?;
                    continue;
                }
                let skip_prompt = last_task_id == Some(global_id);
                let (tx_p, rx_p) = tokio::sync::mpsc::unbounded_channel();
                let process_fut = Box::pin(process_review_task_inner(
                    self.executor,
                    self.root.to_path_buf(),
                    ctx.task.clone(),
                    ctx.path.clone(),
                    ctx.task.specification.clone(),
                    tx_p.clone(),
                    &mut *self.reader,
                    self.shutdown_rx.clone(),
                    skip_prompt,
                ));

                let result = execute_task_with_select(
                    self.writer,
                    &mut self.shutdown_rx,
                    global_id,
                    &ctx.path,
                    process_fut,
                    rx_p,
                    tx_p,
                )
                .await?;

                if result == WorkerResult::Blocked {
                    continue;
                }

                return Ok(Some((Some(global_id.clone()), result)));
            }
        }

        // 4. Process highest priority READY/IN_PROGRESS task
        let ready_tasks_sorted = self.get_sorted_task_ids(manifest, current_resolver_map, |s| {
            s == TaskStatus::Ready || s == TaskStatus::InProgress
        });
        for global_id in &ready_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    warn_missing_task(self.writer, global_id, &ctx.path)?;
                    continue;
                }
                let skip_prompt = last_task_id == Some(global_id);
                let (tx_p, rx_p) = tokio::sync::mpsc::unbounded_channel();
                let process_fut = Box::pin(process_ready_task_inner(
                    self.executor,
                    self.root.to_path_buf(),
                    ctx.task.clone(),
                    ctx.path.clone(),
                    ctx.task.specification.clone(),
                    tx_p.clone(),
                    &mut *self.reader,
                    self.shutdown_rx.clone(),
                    skip_prompt,
                ));

                let result = execute_task_with_select(
                    self.writer,
                    &mut self.shutdown_rx,
                    global_id,
                    &ctx.path,
                    process_fut,
                    rx_p,
                    tx_p,
                )
                .await?;

                if result == WorkerResult::Blocked {
                    continue;
                }

                return Ok(Some((Some(global_id.clone()), result)));
            }
        }

        Ok(None)
    }
}

fn warn_missing_task<W: Write>(writer: &mut W, global_id: &str, path: &Path) -> Result<()> {
    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
        crate::commands::work::utils::timestamp(),
        global_id,
        path.display()
    )?;
    Ok(())
}

async fn execute_task_with_select<F, W>(
    writer: &mut W,
    shutdown_rx: &mut tokio::sync::watch::Receiver<bool>,
    global_id: &str,
    task_path: &Path,
    mut process_fut: Pin<Box<F>>,
    mut rx_p: tokio::sync::mpsc::UnboundedReceiver<String>,
    tx_p: tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<WorkerResult>
where
    F: Future<Output = Result<WorkerResult>> + ?Sized,
    W: Write,
{
    let result = loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    return Ok(WorkerResult::Shutdown);
                }
            }
            res = &mut process_fut => {
                match res {
                    Ok(r) => break r,
                    Err(e) if e.to_string().contains("No such file or directory") => {
                        warn_missing_task(writer, global_id, task_path)?;
                        break WorkerResult::Success;
                    }
                    Err(e) => return Err(e),
                }
            }
            msg = rx_p.recv() => {
                if let Some(msg) = msg {
                    writeln!(writer, "{}", msg)?;
                }
            }
        }
    };

    drop(process_fut);
    // Drain any remaining messages (RE-10)
    drop(tx_p);
    while let Ok(msg) = rx_p.try_recv() {
        writeln!(writer, "{}", msg)?;
    }

    Ok(result)
}

#[cfg(test)]
mod tests;
