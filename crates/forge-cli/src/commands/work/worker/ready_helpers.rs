use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{TaskPulsePaths, WorkerResult};
use anyhow::Result;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use forge_core::workspace::WorkspaceManager;

pub fn is_task_active(task: &registry::Task, pulse: &TaskPulse) -> bool {
    let status = pulse
        .context
        .as_ref()
        .and_then(|c| c.status)
        .unwrap_or(task.status);

    status == TaskStatus::Ready || status == TaskStatus::InProgress
}

pub async fn check_task_health(
    task: &registry::Task,
    pulse: &TaskPulse,
    paths: &TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Option<WorkerResult>> {
    if let Some(context) = &pulse.context {
        if context.rework_count >= 5 && task.status != TaskStatus::DeadLetter {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Rework count reached {}. Escalating to DEAD-LETTER.",
                timestamp(),
                paths.global_id,
                context.rework_count
            ));
            registry::transition_task(
                paths.task_path,
                task.status,
                TaskStatus::DeadLetter,
                Some(AgentRole::Governor),
                Some(paths.global_id),
                None,
            )?;
            return Ok(Some(WorkerResult::Success));
        }
        if context.failure_count >= 3 && task.status != TaskStatus::Stuck {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Failure count reached {}. Transitioning to STUCK.",
                timestamp(),
                paths.global_id,
                context.failure_count
            ));
            registry::transition_task(
                paths.task_path,
                task.status,
                TaskStatus::Stuck,
                Some(AgentRole::Governor),
                Some(paths.global_id),
                None,
            )?;
            return Ok(Some(WorkerResult::Success));
        }
    }
    Ok(None)
}

pub fn prompt_user_to_spawn<R: std::io::BufRead>(
    paths: &TaskPulsePaths<'_>,
    task: &registry::Task,
    role: &AgentRole,
    line_reader: &mut R,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<bool> {
    crate::commands::work::utils::flush_stdin();

    print!(
        "\n[{}] [GOVERNOR] [{}] Task is {}. Spawn {}? (Y/n): ",
        timestamp(),
        paths.global_id,
        task.status,
        role
    );
    std::io::Write::flush(&mut std::io::stdout())?;

    let mut input = String::new();
    if line_reader.read_line(&mut input)? == 0 {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] End of input reached. Pulse yielding.",
            timestamp(),
            paths.global_id
        ));
        return Ok(false);
    }
    let trimmed = input.trim().to_lowercase();
    if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] User declined to spawn {}. Pulse yielding.",
            timestamp(),
            paths.global_id,
            role
        ));
        return Ok(false);
    }
    Ok(true)
}

pub(crate) async fn pre_flight_oracle(
    pulse: &TaskPulse,
    paths: &TaskPulsePaths<'_>,
    _tx: &tokio::sync::mpsc::UnboundedSender<String>,
) -> Result<Option<String>> {
    let role = pulse
        .context
        .as_ref()
        .map_or(AgentRole::Foreman, |c| c.phase.active_role());

    // 1. Hygiene Check (Foreman, Inspector, Auditor)
    let current_phase = pulse
        .context
        .as_ref()
        .map_or(registry::PulsePhase::Idle, |c| c.phase);

    let needs_hygiene_check =
        (role == AgentRole::Foreman || role == AgentRole::Inspector || role == AgentRole::Auditor)
            && (pulse.context.is_none()
                || (current_phase != registry::PulsePhase::Idle
                    && current_phase != registry::PulsePhase::Implementation
                    && current_phase != registry::PulsePhase::ReworkRequired));

    if needs_hygiene_check && paths.workspace_path.exists() {
        let ws_manager = WorkspaceManager::new(paths.workspace_path);
        // Only check hygiene if we are actually inside a work tree.
        if ws_manager.is_inside_work_tree() && !ws_manager.is_sanitary()? {
            return Ok(Some(
                "Workspace contains untracked or uncommitted files (RE-13)".to_string(),
            ));
        }
    }

    // 2. Freshness Check (Inspector / Auditor)
    if let Some(start_ts) = pulse
        .context
        .as_ref()
        .and_then(|c| c.implementation_start_ts)
        .filter(|_| role == AgentRole::Inspector || role == AgentRole::Auditor)
    {
        let findings = TaskPulse::read_findings(paths.cwd, paths.global_id)?;
        let has_fresh_verdict = findings.iter().any(|f| {
            f.entry_type == registry::pulse::FindingType::Verdict && f.timestamp_secs >= start_ts
        });

        if !has_fresh_verdict {
            return Ok(Some(format!(
                "No fresh artifacts found since implementation started at {start_ts}. RE-66 violation."
            )));
        }
    }

    Ok(None)
}
