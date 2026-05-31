use crate::commands::work::orchestrator::TaskContext;
use crate::commands::work::worker::{
    AgentExecutor, TaskPulsePaths, WorkerResult, process_approved_task_inner,
    process_proposed_task_inner, process_ready_task_inner, process_review_task_inner,
};
use anyhow::Result;
use forge_core::pure::graph_solver::DependencyResolver;
use forge_core::registry::{self, TaskStatus};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;

pub struct Dispatcher<'a, E: AgentExecutor, W: Write, R: Read> {
    executor: &'a E,
    root: &'a Path,
    writer: &'a mut W,
    reader: &'a mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
}

impl<'a, E: AgentExecutor, W: Write + Send + 'static, R: Read> Dispatcher<'a, E, W, R> {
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

    pub async fn dispatch(
        &mut self,
        manifest: &registry::Manifest,
        all_tasks: &HashMap<String, TaskContext>,
        current_resolver_map: &HashMap<String, forge_core::pure::graph_solver::ResolverTask>,
    ) -> Result<Option<WorkerResult>> {
        if *self.shutdown_rx.borrow() {
            return Ok(Some(WorkerResult::Shutdown));
        }

        let proposed_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Proposed)
            .map(|(global_id, _)| global_id.clone())
            .collect();

        let review_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Review)
            .map(|(global_id, _)| global_id.clone())
            .collect();

        let approved_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Approved)
            .map(|(global_id, _)| global_id.clone())
            .collect();

        let ready_ids: Vec<String> = current_resolver_map
            .iter()
            .filter(|(_, t)| t.status == TaskStatus::Ready || t.status == TaskStatus::InProgress)
            .map(|(global_id, _)| global_id.clone())
            .collect();

        let proposed_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &proposed_ids,
            current_resolver_map,
            &manifest.production_schedule,
        );
        let review_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &review_ids,
            current_resolver_map,
            &manifest.production_schedule,
        );
        let approved_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &approved_ids,
            current_resolver_map,
            &manifest.production_schedule,
        );
        let ready_tasks_sorted = DependencyResolver::sort_tasks_for_execution_with_schedule(
            &ready_ids,
            current_resolver_map,
            &manifest.production_schedule,
        );

        // 1. Prioritize PROPOSED tasks (HITL Approval)
        for global_id in &proposed_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    writeln!(
                        self.writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                        crate::commands::work::utils::timestamp(),
                        global_id,
                        ctx.path.display()
                    )?;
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
                    Ok(r) => Ok(Some(r)),
                    Err(e) => Err(e),
                };
            }
        }

        // 2. Process highest priority REVIEW task
        for global_id in &review_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    writeln!(
                        self.writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                        crate::commands::work::utils::timestamp(),
                        global_id,
                        ctx.path.display()
                    )?;
                    continue;
                }
                let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
                let mut process_fut = Box::pin(process_review_task_inner(
                    self.executor,
                    self.root.to_path_buf(),
                    ctx.task.clone(),
                    ctx.path.clone(),
                    ctx.task.specification.clone(),
                    tx_p.clone(),
                    &mut *self.reader,
                    self.shutdown_rx.clone(),
                ));

                let result = loop {
                    tokio::select! {
                        _ = self.shutdown_rx.changed() => {
                            if *self.shutdown_rx.borrow() {
                                return Ok(Some(WorkerResult::Shutdown));
                            }
                        }
                        res = &mut process_fut => {
                            match res {
                                Ok(r) => break r,
                                Err(e) if e.to_string().contains("No such file or directory") => {
                                    writeln!(
                                        self.writer,
                                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                                        crate::commands::work::utils::timestamp(),
                                        global_id,
                                        ctx.path.display()
                                    )?;
                                    break WorkerResult::Success;
                                }
                                Err(e) => return Err(e),
                            }
                        }
                        msg = rx_p.recv() => {
                            if let Some(msg) = msg {
                                writeln!(self.writer, "{}", msg)?;
                            }
                        }
                    }
                };

                drop(process_fut);
                // Drain any remaining messages (RE-10)
                drop(tx_p);
                while let Ok(msg) = rx_p.try_recv() {
                    writeln!(self.writer, "{}", msg)?;
                }

                if result == WorkerResult::Blocked {
                    continue;
                }

                return Ok(Some(result));
            }
        }

        // 3. Process highest priority APPROVED task (Integration)
        for global_id in &approved_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    writeln!(
                        self.writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                        crate::commands::work::utils::timestamp(),
                        global_id,
                        ctx.path.display()
                    )?;
                    continue;
                }
                let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
                let mut process_fut = Box::pin(process_approved_task_inner(
                    self.executor,
                    self.root.to_path_buf(),
                    ctx.task.clone(),
                    ctx.path.clone(),
                    ctx.task.specification.clone(),
                    tx_p.clone(),
                    &mut *self.reader,
                    self.shutdown_rx.clone(),
                ));

                let result = loop {
                    tokio::select! {
                        _ = self.shutdown_rx.changed() => {
                            if *self.shutdown_rx.borrow() {
                                return Ok(Some(WorkerResult::Shutdown));
                            }
                        }
                        res = &mut process_fut => {
                            match res {
                                Ok(r) => break r,
                                Err(e) if e.to_string().contains("No such file or directory") => {
                                    writeln!(
                                        self.writer,
                                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                                        crate::commands::work::utils::timestamp(),
                                        global_id,
                                        ctx.path.display()
                                    )?;
                                    break WorkerResult::Success;
                                }
                                Err(e) => return Err(e),
                            }
                        }
                        msg = rx_p.recv() => {
                            if let Some(msg) = msg {
                                writeln!(self.writer, "{}", msg)?;
                            }
                        }
                    }
                };

                drop(process_fut);
                // Drain any remaining messages (RE-10)
                drop(tx_p);
                while let Ok(msg) = rx_p.try_recv() {
                    writeln!(self.writer, "{}", msg)?;
                }

                if result == WorkerResult::Blocked {
                    continue;
                }

                return Ok(Some(result));
            }
        }

        // 4. Process highest priority READY/IN_PROGRESS task
        for global_id in &ready_tasks_sorted {
            if let Some(ctx) = all_tasks.get(global_id) {
                if !ctx.path.exists() {
                    writeln!(
                        self.writer,
                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                        crate::commands::work::utils::timestamp(),
                        global_id,
                        ctx.path.display()
                    )?;
                    continue;
                }
                let (tx_p, mut rx_p) = tokio::sync::mpsc::unbounded_channel();
                let mut process_fut = Box::pin(process_ready_task_inner(
                    self.executor,
                    self.root.to_path_buf(),
                    ctx.task.clone(),
                    ctx.path.clone(),
                    ctx.task.specification.clone(),
                    tx_p.clone(),
                    &mut *self.reader,
                    self.shutdown_rx.clone(),
                ));

                let result = loop {
                    tokio::select! {
                        _ = self.shutdown_rx.changed() => {
                            if *self.shutdown_rx.borrow() {
                                return Ok(Some(WorkerResult::Shutdown));
                            }
                        }
                        res = &mut process_fut => {
                            match res {
                                Ok(r) => break r,
                                Err(e) if e.to_string().contains("No such file or directory") => {
                                    writeln!(
                                        self.writer,
                                        "[{}] [GOVERNOR] [{}] Warning: Task file disappeared after pre-flight: {}",
                                        crate::commands::work::utils::timestamp(),
                                        global_id,
                                        ctx.path.display()
                                    )?;
                                    break WorkerResult::Success;
                                }
                                Err(e) => return Err(e),
                            }
                        }
                        msg = rx_p.recv() => {
                            if let Some(msg) = msg {
                                writeln!(self.writer, "{}", msg)?;
                            }
                        }
                    }
                };

                drop(process_fut);
                // Drain any remaining messages (RE-10)
                drop(tx_p);
                while let Ok(msg) = rx_p.try_recv() {
                    writeln!(self.writer, "{}", msg)?;
                }

                if result == WorkerResult::Blocked {
                    continue;
                }

                return Ok(Some(result));
            }
        }

        Ok(None)
    }
}

#[cfg(test)]
mod tests;
