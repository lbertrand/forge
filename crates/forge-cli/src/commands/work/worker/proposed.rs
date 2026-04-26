use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{TaskPulsePaths, WorkerResult};
use anyhow::Result;
use forge_core::pure::task_machine::PulsePhase;
use forge_core::registry::{self, TaskStatus};
use std::io::{Read, Write};

pub async fn process_proposed_task(
    paths: TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    interactive: bool,
    _shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    process_proposed_task_inner(
        paths,
        tx,
        interactive,
        &mut std::io::stdout(),
        std::io::stdin(),
    )
}

pub fn process_proposed_task_inner<R: Read, W: Write>(
    paths: TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    interactive: bool,
    writer: &mut W,
    reader: R,
) -> Result<WorkerResult> {
    if !interactive {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task is PROPOSED. Awaiting Director approval in interactive mode.",
            timestamp(),
            paths.global_id
        ));
        return Ok(WorkerResult::Success);
    }

    write!(
        writer,
        "\n[{}] [GOVERNOR] [{}] Task is PROPOSED. Approve? (Y/n/r for rework): ",
        timestamp(),
        paths.global_id
    )?;
    writer.flush()?;

    let mut input = String::new();
    let mut line_reader = std::io::BufReader::new(reader);
    use std::io::BufRead;
    if line_reader.read_line(&mut input)? == 0 {
        return Ok(WorkerResult::UserDeclined);
    }
    let choice = input.trim().to_lowercase();

    if choice == "y" || choice == "yes" || choice.is_empty() {
        registry::transition_task(
            paths.task_path,
            TaskStatus::Proposed,
            TaskStatus::Approved,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
        )?;

        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task APPROVED by Director.",
            timestamp(),
            paths.global_id
        ));
        Ok(WorkerResult::Success)
    } else if choice == "r" || choice == "rework" {
        write!(writer, "Enter rework instructions for agents: ")?;
        writer.flush()?;
        let mut feedback = String::new();
        line_reader.read_line(&mut feedback)?;
        let feedback = feedback.trim();

        if !feedback.is_empty() {
            registry::TaskPulse::append_finding(
                paths.cwd,
                paths.global_id,
                registry::pulse::FindingLogEntry {
                    timestamp_secs: crate::commands::work::utils::timestamp_secs(),
                    agent: "DIRECTOR".to_string(),
                    verdict: None,
                    details: feedback.to_string(),
                    entry_type: registry::pulse::FindingType::StateChange,
                    extra: std::collections::BTreeMap::new(),
                    data: None,
                },
            )?;
        } else {
            registry::TaskPulse::append_finding(
                paths.cwd,
                paths.global_id,
                registry::pulse::FindingLogEntry {
                    timestamp_secs: crate::commands::work::utils::timestamp_secs(),
                    agent: "DIRECTOR".to_string(),
                    verdict: None,
                    details: "Director rejected proposal without specific comments.".to_string(),
                    entry_type: registry::pulse::FindingType::StateChange,
                    extra: std::collections::BTreeMap::new(),
                    data: None,
                },
            )?;
        }

        let mut pulse = registry::TaskPulse::read(paths.cwd, paths.global_id)?;

        let mut context = pulse.context.unwrap_or_default();
        context.rework_count += 1;
        let rework_count = context.rework_count;

        // Signal Foreman for rework
        if rework_count < 3 {
            context.phase = PulsePhase::ReworkRequired;
        }
        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;

        // Mandate rework via transition_task
        let final_status = if rework_count >= 3 {
            TaskStatus::Stuck
        } else {
            TaskStatus::Ready
        };

        registry::transition_task(
            paths.task_path,
            TaskStatus::Proposed,
            final_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
        )?;

        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task REJECTED by Director (Rework #{}).",
            timestamp(),
            paths.global_id,
            rework_count
        ));
        Ok(WorkerResult::Success)
    } else {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] User declined to approve {}. Yielding.",
            timestamp(),
            paths.global_id,
            paths.global_id
        ));
        Ok(WorkerResult::UserDeclined)
    }
}
