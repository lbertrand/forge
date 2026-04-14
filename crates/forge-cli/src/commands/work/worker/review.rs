use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    SpawnConfig, TaskPulsePaths, handle_task_error, spawn_agent, sync_status_from_workspace,
};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

#[allow(clippy::too_many_arguments)]
pub async fn process_review_task(
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    blueprint_path: Option<PathBuf>,
    specification_path: Option<PathBuf>,
    vision_path: Option<PathBuf>,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    max_agents_per_pulse: u32,
    interactive: bool,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let spec_id = specification_path
        .as_ref()
        .and_then(|p| {
            let stem = p.file_stem()?.to_str()?;
            if stem == "specification" {
                p.parent()?.file_name()?.to_str()
            } else {
                Some(stem.split('_').next().unwrap_or(stem))
            }
        })
        .unwrap_or("UNKNOWN");
    let global_id = format!("{}-{}-{}", spec_id, task.blueprint, task.id);

    let ws_manager = WorkspaceManager::new(cwd.clone());
    let workspace_path = ws_manager.provision_workspace(&global_id)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        global_id: &global_id,
        task_path: &task_path,
        blueprint_path: blueprint_path.as_deref(),
        specification_path: specification_path.as_deref(),
        vision_path: vision_path.as_deref(),
        workspace_path: &workspace_path,
    };

    let mut agents_run = 0;

    loop {
        if !interactive && agents_run >= max_agents_per_pulse {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Max agent threshold reached ({}) for this pulse. Yielding.",
                timestamp(),
                paths.global_id,
                max_agents_per_pulse
            ));
            break;
        }

        let current_task = registry::read_task(paths.task_path)?;
        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let role = pulse.context.as_ref().and_then(|c| c.assigned_role);

        // Terminate if task is no longer in REVIEW status
        // EXCEPT if it is PROPOSED and the baton was passed to FOREMAN (legacy support)
        if current_task.status != TaskStatus::Review {
            if current_task.status == TaskStatus::Proposed && role == Some(AgentRole::Foreman) {
                // Continue loop for legacy baton passing
            } else {
                break;
            }
        }

        // If in REVIEW status but no role assigned, something is wrong or finished
        let role = role.unwrap_or(AgentRole::Chief);

        let persona = match role {
            AgentRole::Chief => "chief",
            AgentRole::Foreman => "foreman",
            _ => "chief",
        };

        if let Err(e) = try_process_review_task(TaskProcessingContext {
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona,
            global_id: &global_id,
            spec_id,
            shutdown_rx: shutdown_rx.clone(),
        })
        .await
        {
            if e.to_string() == "Shutdown requested by user" {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Pulse aborted by user (CTRL-C).",
                    timestamp(),
                    paths.global_id
                ));
                break;
            }
            handle_task_error(
                paths,
                e,
                &tx,
                persona,
                current_task.status,
                shutdown_rx.clone(),
            )
            .await?;
            break;
        }

        agents_run += 1;

        // Check if task status has transitioned away from review
        let current_task = registry::read_task(paths.task_path)?;
        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let next_role = pulse.context.as_ref().and_then(|c| c.assigned_role);

        if current_task.status != TaskStatus::Review {
            if current_task.status == TaskStatus::Proposed && next_role == Some(AgentRole::Foreman)
            {
                // Continue for legacy handover
            } else {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Task transitioned to {}. Review pulse complete.",
                    timestamp(),
                    paths.global_id,
                    current_task.status
                ));
                break;
            }
        }

        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let next_role = pulse.context.as_ref().and_then(|c| c.assigned_role);

        // Check if baton exists for next agent
        if let Some(role) = next_role {
            if interactive {
                print!(
                    "\n[{}] [GOVERNOR] [{}] Next agent in sequence: {}. Proceed? (Y/n): ",
                    timestamp(),
                    paths.global_id,
                    role
                );
                std::io::Write::flush(&mut std::io::stdout())?;
                let mut input = String::new();
                std::io::stdin().read_line(&mut input)?;
                let trimmed = input.trim().to_lowercase();
                if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
                    let _ = tx.send(format!(
                        "[{}] [GOVERNOR] [{}] User stopped pulse after {} agents.",
                        timestamp(),
                        paths.global_id,
                        agents_run
                    ));
                    break;
                }
            }
        } else {
            break;
        }
    }

    Ok(())
}

struct TaskProcessingContext<'a> {
    paths: TaskPulsePaths<'a>,
    task: &'a registry::Task,
    tx: &'a tokio::sync::mpsc::UnboundedSender<String>,
    role: AgentRole,
    persona: &'a str,
    global_id: &'a str,
    spec_id: &'a str,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
}

async fn try_process_review_task(ctx: TaskProcessingContext<'_>) -> Result<()> {
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        ctx.paths.global_id
    ));

    spawn_agent(
        ctx.paths.cwd,
        SpawnConfig {
            workspace_path: ctx.paths.workspace_path,
            task_id: ctx.paths.task_id,
            global_id: ctx.global_id,
            specification_id: ctx.spec_id,
            blueprint_id: &ctx.task.blueprint,
            persona_name: ctx.persona,

            extra_instruction: None,
            timeout_minutes: None,
            task_path: Some(ctx.paths.task_path),
            blueprint_path: ctx.paths.blueprint_path,
            specification_path: ctx.paths.specification_path,
            vision_path: ctx.paths.vision_path,
        },
        ctx.shutdown_rx.clone(),
    )
    .await?;

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Synchronizing task state from workspace...",
        timestamp(),
        ctx.paths.global_id
    ));
    sync_status_from_workspace(
        ctx.paths.cwd,
        ctx.paths.workspace_path,
        ctx.paths.task_path,
        ctx.global_id,
        ctx.task,
    )?;

    let updated_task = registry::read_task(ctx.paths.task_path)?;
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.assigned_role.is_some_and(|r| r != ctx.role)
    } else {
        false
    };

    if updated_task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review pulse. Moving to DEAD-LETTER.",
            timestamp(),
            ctx.paths.global_id
        ));
        
        registry::transition_task(
            ctx.paths.task_path,
            updated_task.status,
            TaskStatus::DeadLetter,
            Some(AgentRole::Governor),
            Some(ctx.paths.global_id),
        )?;
    } else {
        if updated_task.status == TaskStatus::Review && !baton_passed {
            anyhow::bail!(
                "Review pulse finished but baton was not passed (Task remains in REVIEW)."
            );
        }
    }

    // Re-read pulse before final write to ensure we don't overwrite status changes
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {})",
        timestamp(),
        ctx.paths.global_id,
        registry::read_task(ctx.paths.task_path)?.status
    ));

    updated_pulse.write(ctx.paths.cwd, ctx.global_id)?;

    Ok(())
}
