use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, SpawnConfig, spawn_agent};
use anyhow::Result;
use forge_core::registry::Task;
use std::io::Write;
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub async fn escalate_dead_letter<W: Write>(
    executor: &impl AgentExecutor,
    cwd: &Path,
    task: &Task,
    task_path: &Path,
    blueprint_path: &Path,
    specification_path: &Path,
    vision_path: &Option<PathBuf>,
    specification_id: &str,
    writer: &mut W,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&global_id);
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
            task_id: &task.id,
            global_id: &global_id,
            specification_id,
            blueprint_id: &task.blueprint,
            persona_name: "planner",
            extra_instruction: Some(&instruction),
            timeout_minutes: None,
            task_path: Some(task_path),
            blueprint_path: Some(blueprint_path),
            specification_path: Some(specification_path),
            vision_path: vision_path.as_deref(),
        },
        shutdown_rx,
    )
    .await?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn escalate_stuck_task<W: Write>(
    executor: &impl AgentExecutor,
    cwd: &Path,
    task: &Task,
    task_path: &Path,
    blueprint_path: &Path,
    specification_path: &Path,
    vision_path: &Option<PathBuf>,
    specification_id: &str,
    writer: &mut W,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&global_id);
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
            task_id: &task.id,
            global_id: &global_id,
            specification_id,
            blueprint_id: &task.blueprint,
            persona_name: "planner",
            extra_instruction: Some(&instruction),
            timeout_minutes: None,
            task_path: Some(task_path),
            blueprint_path: Some(blueprint_path),
            specification_path: Some(specification_path),
            vision_path: vision_path.as_deref(),
        },
        shutdown_rx,
    )
    .await?;

    Ok(())
}
