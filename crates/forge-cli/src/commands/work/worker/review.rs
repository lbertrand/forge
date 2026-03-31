use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    SpawnConfig, TaskPulsePaths, handle_task_error, spawn_agent, sync_status_from_workspace,
};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;
pub async fn process_review_task(
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    blueprint_path: PathBuf,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    max_agents_per_pulse: u32,
    interactive: bool,
) -> Result<()> {
    let ws_manager = WorkspaceManager::new(cwd.clone());
    let workspace_path = ws_manager.provision_workspace(&task.id)?;

    let paths = TaskPulsePaths {
        cwd: &cwd,
        task_id: &task.id,
        task_path: &task_path,
        blueprint_path: &blueprint_path,
        workspace_path: &workspace_path,
    };

    let mut agents_run = 0;

    loop {
        if !interactive && agents_run >= max_agents_per_pulse {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Max agent threshold reached ({}) for this review pulse. Yielding.",
                timestamp(),
                paths.task_id,
                max_agents_per_pulse
            ));
            break;
        }

        let current_task = registry::read_task(paths.task_path)?;
        if current_task.status != TaskStatus::Review {
            break;
        }

        let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
        let role = if let Some(context) = &pulse.context {
            context.assigned_role.unwrap_or(AgentRole::Chief)
        } else {
            AgentRole::Chief
        };

        let persona = match role {
            AgentRole::Inspector => "inspector",
            AgentRole::Foreman => "foreman",
            AgentRole::Auditor => "auditor",
            AgentRole::Analyst => "analyst",
            AgentRole::Planner => "planner",
            AgentRole::Chief => "chief",
            AgentRole::Smith => "smith",
        };

        if let Err(e) = try_process_review_task(paths, &current_task, &tx, role, persona).await {
            handle_task_error(paths, e, &tx, persona, TaskStatus::Review).await?;
            break;
        }

        agents_run += 1;

        // Check if task status has transitioned away from review (e.g. to APPROVED)
        let current_task = registry::read_task(paths.task_path)?;
        if current_task.status != TaskStatus::Review {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Task transitioned to {}. Review pulse complete.",
                timestamp(),
                paths.task_id,
                current_task.status
            ));
            break;
        }

        // Check if baton was passed to next reviewer
        let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
        let next_role = pulse.context.as_ref().and_then(|c| c.assigned_role);
        if let Some(next) = next_role {
            if next == role {
                // Baton was not actually passed to a NEW role, break to avoid infinite loop
                // if the agent didn't change status but we are still in the loop.
                // However, try_process_review_task already checks baton_passed.
                break;
            }
            if interactive {
                print!(
                    "\n[{}] [GOVERNOR] [{}] Next agent in sequence: {}. Proceed? (Y/n): ",
                    timestamp(),
                    paths.task_id,
                    next
                );
                std::io::Write::flush(&mut std::io::stdout())?;
                let mut input = String::new();
                std::io::stdin().read_line(&mut input)?;
                let trimmed = input.trim().to_lowercase();
                if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
                    let _ = tx.send(format!(
                        "[{}] [GOVERNOR] [{}] User stopped review pulse after {} agents.",
                        timestamp(),
                        paths.task_id,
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

async fn try_process_review_task(
    paths: TaskPulsePaths<'_>,
    _task: &registry::Task,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    role: AgentRole,
    persona: &str,
) -> Result<()> {
    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        paths.task_id
    ));

    spawn_agent(
        paths.cwd,
        SpawnConfig {
            workspace_path: paths.workspace_path,
            task_id: paths.task_id,
            persona_name: persona,
            extra_instruction: None,
            timeout_minutes: None,
            task_path: Some(paths.task_path),
            blueprint_path: Some(paths.blueprint_path),
        },
    )
    .await?;

    let _ = tx.send(format!(
        "[{}] [GOVERNOR] [{}] Synchronizing task state from workspace...",
        timestamp(),
        paths.task_id
    ));
    sync_status_from_workspace(paths.cwd, paths.workspace_path, paths.task_path)?;

    let updated_task = registry::read_task(paths.task_path)?;
    let updated_pulse = registry::TaskPulse::read(paths.cwd, paths.task_id)?;

    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.assigned_role.is_some_and(|r| r != role)
    } else {
        false
    };

    if updated_task
        .findings
        .iter()
        .any(|f| f.verdict == "LOGICALLY_IMPOSSIBLE")
    {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Agent reported LOGICAL IMPOSSIBILITY during Review pulse. Moving to DEAD-LETTER.",
            timestamp(),
            paths.task_id
        ));
        let mut t = updated_task.clone();
        t.status = TaskStatus::DeadLetter;
        registry::write_task(paths.task_path, &t)?;
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {})",
            timestamp(),
            paths.task_id,
            updated_task.status
        ));

        if updated_task.status == TaskStatus::Review && !baton_passed {
            anyhow::bail!(
                "Review pulse finished but baton was not passed (Task remains in REVIEW)."
            );
        }
    }

    updated_pulse.write(paths.cwd, paths.task_id)?;

    Ok(())
}

