use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{SpawnConfig, TaskPulsePaths, handle_task_error, spawn_agent};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

#[allow(clippy::too_many_arguments)]
pub async fn process_ready_task(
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
        let next_role = pulse.context.as_ref().map(|c| c.phase.active_role());

        if current_task.status != TaskStatus::Ready
            && current_task.status != TaskStatus::InProgress
            && !(current_task.status == TaskStatus::Review
                && (next_role == Some(AgentRole::Chief) || next_role == Some(AgentRole::Foreman)))
            && !(current_task.status == TaskStatus::Proposed
                && next_role == Some(AgentRole::Foreman))
        {
            break;
        }

        let role = if let Some(context) = &pulse.context {
            let derived_role = context.phase.active_role();
            if derived_role == AgentRole::Smith && context.failure_count >= 3 {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Escalating to INSPECTOR due to {} previous implementation failures.",
                    timestamp(),
                    paths.global_id,
                    context.failure_count
                ));
                AgentRole::Inspector
            } else if derived_role != AgentRole::Foreman {
                derived_role
            } else if context.failure_count >= 3 {
                // This case handles Foreman when it's supposed to route but we reached threshold
                // (though Foreman RULE-11 usually handles this by setting STUCK)
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Escalating to INSPECTOR due to {} previous implementation failures.",
                    timestamp(),
                    paths.global_id,
                    context.failure_count
                ));
                AgentRole::Inspector
            } else {
                let _ = tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Assigning SMITH persona for implementation.",
                    timestamp(),
                    paths.global_id
                ));
                AgentRole::Smith
            }
        } else {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Assigning SMITH persona for initial implementation.",
                timestamp(),
                paths.global_id
            ));
            AgentRole::Smith
        };

        let persona = match role {
            AgentRole::Inspector => "inspector",
            AgentRole::Foreman => "foreman",
            AgentRole::Auditor => "auditor",
            AgentRole::Analyst => "analyst",
            AgentRole::Planner => "planner",
            AgentRole::Chief => "chief",
            AgentRole::Smith => "smith",
            AgentRole::Governor => "governor",
        };

        if let Err(e) = try_process_ready_task(TaskProcessingContext {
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

        // Check if task status has transitioned away from implementation OR review
        let current_task = registry::read_task(paths.task_path)?;
        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let next_role = pulse.context.as_ref().map(|c| c.phase.active_role());

        if current_task.status != TaskStatus::Ready
            && current_task.status != TaskStatus::InProgress
            && !(current_task.status == TaskStatus::Review
                && (next_role == Some(AgentRole::Chief) || next_role == Some(AgentRole::Foreman)))
            && !(current_task.status == TaskStatus::Proposed
                && next_role == Some(AgentRole::Foreman))
        {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Task transitioned to {}. Implementation pulse complete.",
                timestamp(),
                paths.global_id,
                current_task.status
            ));
            break;
        }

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

async fn try_process_ready_task(ctx: TaskProcessingContext<'_>) -> Result<()> {
    let phase = if ctx.task.status == TaskStatus::Review {
        "Review"
    } else {
        "Implementation"
    };
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] {} pulse START",
        timestamp(),
        ctx.paths.global_id,
        phase
    ));

    let pulse_timeout = if ctx.role == AgentRole::Inspector || ctx.role == AgentRole::Auditor {
        Some(120)
    } else {
        None
    };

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
            timeout_minutes: pulse_timeout,
            task_path: Some(ctx.paths.task_path),
            blueprint_path: ctx.paths.blueprint_path,
            specification_path: ctx.paths.specification_path,
            vision_path: ctx.paths.vision_path,
        },
        ctx.shutdown_rx.clone(),
    )
    .await?;

    let updated_task = registry::read_task(ctx.paths.task_path)?;
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    // Check for logical impossibility in findings.log
    let findings = registry::TaskPulse::read_findings(ctx.paths.cwd, ctx.global_id)?;
    if findings
        .iter()
        .any(|f| f.verdict.as_deref() == Some("LOGICALLY_IMPOSSIBLE"))
    {
        let _ = ctx.tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY. Transitioning to DEAD-LETTER.",
            timestamp(),
            ctx.paths.global_id
        ));

        registry::transition_task(
            ctx.paths.task_path,
            updated_task.status,
            TaskStatus::DeadLetter,
            Some(AgentRole::Governor),
            Some(ctx.global_id),
        )?;

        return Ok(());
    }

    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.phase.active_role() != ctx.role
    } else {
        false
    };

    if (updated_task.status == TaskStatus::Ready || updated_task.status == TaskStatus::InProgress)
        && !baton_passed
    {
        if updated_task.status == TaskStatus::InProgress {
            anyhow::bail!("Pulse incomplete: Task remained IN_PROGRESS after execution.");
        } else {
            anyhow::bail!(
                "Pulse finished but baton was not passed (Task remains READY). check agent logs."
            );
        }
    }

    // Re-read pulse before final write to ensure we don't overwrite status changes
    // made by transition_task or other tools.
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] {} pulse FINISHED (New Status: {})",
        timestamp(),
        ctx.paths.global_id,
        phase,
        registry::read_task(ctx.paths.task_path)?.status
    ));

    updated_pulse.write(ctx.paths.cwd, ctx.global_id)?;

    Ok(())
}
