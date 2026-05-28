use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, SpawnConfig, WorkerResult, spawn_agent};
use anyhow::Result;
use forge_core::registry::Task;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub async fn escalate_dead_letter<W: Write, R: std::io::Read>(
    executor: &impl AgentExecutor,
    cwd: &Path,
    task: &Task,
    task_path: &Path,
    blueprint_path: &Path,
    specification_path: &Path,
    vision_path: &Option<PathBuf>,
    specification_id: &str,
    writer: &mut W,
    reader: &mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);

    write!(
        writer,
        "\n[{}] [GOVERNOR] [{}] Logical impossibility detected. Spawn PLANNER for Crisis Dialogue? (Y/n): ",
        timestamp(),
        global_id
    )?;
    writer.flush()?;

    let mut input = String::new();
    let mut line_reader = std::io::BufReader::new(reader);
    if line_reader.read_line(&mut input)? == 0 {
        return Ok(WorkerResult::UserDeclined);
    }
    let trimmed = input.trim().to_lowercase();
    if trimmed != "y" && trimmed != "yes" {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [{}] User declined escalation. Facility IDLE.",
            timestamp(),
            global_id
        )?;
        return Ok(WorkerResult::UserDeclined);
    }

    let workspace_path = cwd.join("forge/_runtime/workspaces").join(&global_id);
    std::fs::create_dir_all(&workspace_path)?;

    let instruction = format!(
        "CRISIS DIALOGUE: Task {} is marked as DEAD-LETTER. Revision of Blueprint {} required.",
        task.id, task.blueprint
    );

    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning PLANNER for DEAD-LETTER resolution...",
        timestamp(),
        global_id
    )?;

    spawn_agent(
        executor,
        SpawnConfig {
            project_root: cwd,
            workspace_path: &workspace_path,
            task_id: Some(&task.id),
            global_id: Some(&global_id),
            specification_id: Some(specification_id),
            blueprint_id: Some(&task.blueprint),
            persona_name: "planner",
            is_interactive: false,
            extra_instruction: Some(&instruction),
            timeout_minutes: None,
            task_path: Some(task_path),
            blueprint_path: Some(blueprint_path),
            specification_path: Some(specification_path),
            vision_path: vision_path.as_deref(),
            facility_context_path: None,
            manifest_path: None,
        },
        shutdown_rx,
    )
    .await?;

    Ok(WorkerResult::Success)
}

#[allow(clippy::too_many_arguments)]
pub async fn escalate_stuck_task<W: Write, R: std::io::Read>(
    executor: &impl AgentExecutor,
    cwd: &Path,
    task: &Task,
    task_path: &Path,
    blueprint_path: &Path,
    specification_path: &Path,
    vision_path: &Option<PathBuf>,
    specification_id: &str,
    writer: &mut W,
    reader: &mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);

    write!(
        writer,
        "\n[{}] [GOVERNOR] [{}] Task is STUCK. Spawn PLANNER for Crisis Dialogue? (Y/n): ",
        timestamp(),
        global_id
    )?;
    writer.flush()?;

    let mut input = String::new();
    let mut line_reader = std::io::BufReader::new(reader);
    if line_reader.read_line(&mut input)? == 0 {
        return Ok(WorkerResult::UserDeclined);
    }
    let trimmed = input.trim().to_lowercase();
    if trimmed != "y" && trimmed != "yes" {
        writeln!(
            writer,
            "[{}] [GOVERNOR] [{}] User declined escalation. Facility IDLE.",
            timestamp(),
            global_id
        )?;
        return Ok(WorkerResult::UserDeclined);
    }

    let workspace_path = cwd.join("forge/_runtime/workspaces").join(&global_id);
    std::fs::create_dir_all(&workspace_path)?;

    let instruction = format!(
        "CRISIS DIALOGUE: Task {} is STUCK due to repeated failures. Analyze audit findings and propose refinements.",
        task.id
    );

    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning PLANNER for STUCK task resolution...",
        timestamp(),
        global_id
    )?;

    spawn_agent(
        executor,
        SpawnConfig {
            project_root: cwd,
            workspace_path: &workspace_path,
            task_id: Some(&task.id),
            global_id: Some(&global_id),
            specification_id: Some(specification_id),
            blueprint_id: Some(&task.blueprint),
            persona_name: "planner",
            is_interactive: false,
            extra_instruction: Some(&instruction),
            timeout_minutes: None,
            task_path: Some(task_path),
            blueprint_path: Some(blueprint_path),
            specification_path: Some(specification_path),
            vision_path: vision_path.as_deref(),
            facility_context_path: None,
            manifest_path: None,
        },
        shutdown_rx,
    )
    .await?;

    Ok(WorkerResult::Success)
}
