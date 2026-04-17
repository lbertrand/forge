use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::TaskPulsePaths;
use anyhow::Result;
use forge_core::registry::{self, TaskStatus};
use std::io::Write;

pub async fn process_proposed_task(
    paths: TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    interactive: bool,
    _shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    process_proposed_task_inner(
        paths,
        tx,
        interactive,
        &mut std::io::stdout(),
        std::iter::from_fn(|| {
            let mut s = String::new();
            std::io::stdin().read_line(&mut s).ok()?;
            Some(s)
        }),
    )
    .await
}

pub async fn process_proposed_task_inner(
    paths: TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    interactive: bool,
    writer: &mut (dyn Write + Send),
    mut inputs: impl Iterator<Item = String> + Send,
) -> Result<()> {
    if !interactive {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task is PROPOSED. Awaiting Director approval.",
            timestamp(),
            paths.global_id
        ));
        return Ok(());
    }

    let task = registry::read_task(paths.task_path)?;

    writeln!(writer, "\n--- HITL APPROVAL GATE: {} ---", paths.global_id)?;
    writeln!(writer, "Title: {}", task.title)?;

    writeln!(writer, "\n(Check findings.log for review results)")?;

    write!(writer, "\nApprove this task? (Y/n): ")?;
    writer.flush()?;

    let response = inputs.next().unwrap_or_default().trim().to_lowercase();

    if response.is_empty() || response == "y" || response == "yes" {
        registry::transition_task(
            paths.task_path,
            task.status,
            TaskStatus::Approved,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
        )?;

        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task APPROVED by Director.",
            timestamp(),
            paths.global_id
        ));
    } else {
        write!(writer, "Provide feedback for rework: ")?;
        writer.flush()?;
        let feedback = inputs.next().unwrap_or_default();
        let feedback = feedback.trim();

        let details = if feedback.is_empty() {
            "Director rejected proposal without specific comments.".to_string()
        } else {
            feedback.to_string()
        };

        // Update pulse with feedback finding in findings.log
        let timestamp_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        registry::TaskPulse::append_finding(
            paths.cwd,
            paths.global_id,
            registry::pulse::FindingLogEntry {
                timestamp_secs,
                agent: "DIRECTOR".to_string(),
                entry_type: registry::pulse::FindingType::Verdict,
                verdict: Some("REWORK".to_string()),
                details,
                data: None,
                extra: Default::default(),
            },
        )?;

        // Increment rework_count in pulse state (S0012)
        let mut pulse = registry::TaskPulse::read(paths.cwd, paths.global_id)?;

        let mut context = pulse.context.unwrap_or_default();
        context.rework_count += 1;
        let rework_count = context.rework_count;
        
        // Also set assigned_role to FOREMAN for rework if not stuck
        if rework_count < 3 {
            context.assigned_role = Some(registry::AgentRole::Foreman);
        }
        pulse.context = Some(context);
        pulse.write(paths.cwd, paths.global_id)?;

        // Mandate rework via transition_task
        let next_status = if rework_count >= 3 {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] REWORK THRESHOLD REACHED (3). Moving to STUCK.",
                timestamp(),
                paths.global_id
            ));
            TaskStatus::Stuck
        } else {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] Task REJECTED by Director (Rework #{}). Returning to READY.",
                timestamp(),
                paths.global_id,
                rework_count
            ));
            TaskStatus::Ready
        };

        registry::transition_task(
            paths.task_path,
            task.status,
            next_status,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
        )?;

        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task rejection processed.",
            timestamp(),
            paths.global_id
        ));
    }

    Ok(())
}
