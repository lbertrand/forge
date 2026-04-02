use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::TaskPulsePaths;
use anyhow::Result;
use forge_core::registry::{self, TaskPulse, TaskStatus};
use std::io::{BufRead, Write};

pub async fn process_proposed_task(
    paths: TaskPulsePaths<'_>,
    tx: &tokio::sync::mpsc::UnboundedSender<String>,
    interactive: bool,
) -> Result<()> {
    if !interactive {
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task is PROPOSED. Run with -i for interactive approval.",
            timestamp(),
            paths.task_id
        ));
        return Ok(());
    }

    let pulse = TaskPulse::read(paths.cwd, paths.task_id)?;
    let mut task = registry::read_task(paths.task_path)?;

    println!("\n--- HITL APPROVAL GATE: {} ---", paths.task_id);
    println!("Title: {}", task.title);

    if let Some(review) = &pulse.review {
        println!("\nREVIEW SUMMARY:");
        println!("{}", review.summary);
        println!("\nVERDICTS:");
        for (gate, result) in &review.quality_gates {
            println!("  - {}: {}", gate, result);
        }
    } else {
        println!("\nNO FORMAL REVIEW PACKAGE FOUND. CHECKING FINDINGS:");
        for finding in &pulse.findings {
            println!("\n[{}] verdict: {}", finding.agent, finding.verdict);
            println!("{}", finding.details);
        }
    }

    print!("\nApprove this task? (Y/n): ");
    std::io::stdout().flush()?;

    let mut response = String::new();
    let mut stdin = std::io::stdin().lock();
    stdin.read_line(&mut response)?;
    let response = response.trim().to_lowercase();

    if response.is_empty() || response == "y" || response == "yes" {
        task.status = TaskStatus::Approved;
        registry::write_task(paths.task_path, &task)?;
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task APPROVED by Director.",
            timestamp(),
            paths.task_id
        ));
    } else {
        print!("Provide feedback for rework: ");
        std::io::stdout().flush()?;
        let mut feedback = String::new();
        stdin.read_line(&mut feedback)?;
        let feedback = feedback.trim();

        // Mandate rework
        task.status = TaskStatus::Ready;
        task.findings.push(registry::Finding {
            agent: "DIRECTOR".to_string(),
            timestamp_secs: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            verdict: "REWORK".to_string(),
            details: if feedback.is_empty() {
                "Director rejected proposal without specific comments.".to_string()
            } else {
                feedback.to_string()
            },
            data: None,
        });
        registry::write_task(paths.task_path, &task)?;
        
        let _ = tx.send(format!(
            "[{}] [GOVERNOR] [{}] Task REJECTED by Director. Returning to READY.",
            timestamp(),
            paths.task_id
        ));
    }

    Ok(())
}
