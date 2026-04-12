use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::TaskPulsePaths;
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};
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

    let pulse = TaskPulse::read(paths.cwd, paths.global_id)?;
    let task = registry::read_task(paths.task_path)?;

    writeln!(writer, "\n--- HITL APPROVAL GATE: {} ---", paths.global_id)?;
    writeln!(writer, "Title: {}", task.title)?;

    if let Some(review) = &pulse.review {
        writeln!(writer, "\nREVIEW SUMMARY:")?;
        writeln!(writer, "{}", review.summary)?;
        writeln!(writer, "\nVERDICTS:")?;
        for (gate, result) in &review.quality_gates {
            writeln!(writer, "  - {}: {}", gate, result)?;
        }
    } else {
        writeln!(
            writer,
            "\nNO FORMAL REVIEW PACKAGE FOUND. CHECKING FINDINGS:"
        )?;
        for finding in &pulse.findings {
            writeln!(writer, "\n[{}] verdict: {}", finding.agent, finding.verdict)?;
            writeln!(writer, "{}", finding.details)?;
        }
    }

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

        // Mandate rework via transition_task
        registry::transition_task(
            paths.task_path,
            task.status,
            TaskStatus::Ready,
            Some(registry::AgentRole::Governor),
            Some(paths.global_id),
        )?;

        // Update pulse with feedback finding
        let mut pulse = registry::TaskPulse::read(paths.cwd, paths.global_id)?;
        pulse.findings.push(registry::Finding {
            agent: "DIRECTOR".to_string(),
            timestamp_secs: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            verdict: "REWORK".to_string(),
            details,
            data: None,
        });
        
        // Also set assigned_role to FOREMAN for rework
        if let Some(ctx) = &mut pulse.context {
            ctx.assigned_role = Some(registry::AgentRole::Foreman);
        }
        
        pulse.write(paths.cwd, paths.global_id)?;

        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task REJECTED by Director. Returning to READY.",
            timestamp(),
            paths.global_id
        ));
    }

    Ok(())
}
