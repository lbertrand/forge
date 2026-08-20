use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{AgentExecutor, SpawnConfig, WorkerResult, spawn_agent};
use anyhow::Result;
use forge_core::registry::{AgentRole, Task, TaskPulse, TaskStatus, transition_task};
use std::io::{BufRead, Write};
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub async fn escalate_dead_letter<W: Write, R: BufRead>(
    executor: &impl AgentExecutor,
    cwd: &Path,
    task: &Task,
    specification_id: &str,
    writer: &mut W,
    reader: &mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);

    crate::commands::work::utils::flush_stdin();
    write!(
        writer,
        "\n[{}] [GOVERNOR] [{}] Logical impossibility detected. Crisis options:\n  (i) Interactive PLANNER\n  (a) Autonomous PLANNER\n  (q) Quit\nSelect option [i/a/q] (default: i): ",
        timestamp(),
        global_id
    )?;
    writer.flush()?;

    let mut input = String::new();
    if reader.read_line(&mut input)? == 0 {
        return Ok(WorkerResult::UserDeclined);
    }
    let trimmed = input.trim().to_lowercase();
    let (is_interactive, persona) = match trimmed.as_str() {
        "a" | "auto" | "autonomous" => (false, "planner"),
        "q" | "quit" | "n" | "no" => {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [{}] User declined escalation. Facility IDLE.",
                timestamp(),
                global_id
            )?;
            return Ok(WorkerResult::UserDeclined);
        }
        _ => (true, "planner"),
    };

    // Reset counters upon escalation approval so the task is not immediately stuck again
    if let Ok(mut pulse) = TaskPulse::read(cwd, &global_id)
        && let Some(ctx) = pulse.context.as_mut()
    {
        ctx.failure_count = 0;
        ctx.rework_count = 0;
        let _ = pulse.write(cwd, &global_id);
    }

    let workspace_path = cwd.join("forge/_runtime/workspaces").join(&global_id);
    std::fs::create_dir_all(&workspace_path)?;

    let mode_str = if is_interactive {
        "INTERACTIVE"
    } else {
        "AUTONOMOUS"
    };
    let instruction = format!(
        "CRISIS DIALOGUE ({}): Task {} is marked as DEAD-LETTER. Revision of Blueprint {} required.",
        mode_str, task.id, task.blueprint
    );

    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning PLANNER ({}) for DEAD-LETTER resolution...",
        timestamp(),
        global_id,
        mode_str
    )?;

    let mut config = SpawnConfig::new(cwd, &workspace_path, persona);
    config.task_id = Some(&task.id);
    config.global_id = Some(&global_id);
    config.specification_id = Some(specification_id);
    config.blueprint_id = Some(&task.blueprint);
    config.is_interactive = is_interactive;
    config.extra_instruction = Some(&instruction);

    spawn_agent(executor, config, shutdown_rx).await?;

    Ok(WorkerResult::Success)
}

#[allow(clippy::too_many_arguments)]
pub async fn escalate_stuck_task<W: Write, R: BufRead>(
    executor: &impl AgentExecutor,
    cwd: &Path,
    task: &Task,
    specification_id: &str,
    writer: &mut W,
    reader: &mut R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let global_id = format!("{}-{}-{}", specification_id, task.blueprint, task.id);

    crate::commands::work::utils::flush_stdin();
    write!(
        writer,
        "\n[{}] [GOVERNOR] [{}] Task is STUCK. Crisis options:\n  (i) Interactive FOREMAN\n  (a) Autonomous FOREMAN\n  (q) Quit\nSelect option [i/a/q] (default: i): ",
        timestamp(),
        global_id
    )?;
    writer.flush()?;

    let trimmed = {
        let mut input = String::new();
        if reader.read_line(&mut input)? == 0 {
            return Ok(WorkerResult::UserDeclined);
        }
        input.trim().to_lowercase()
    };

    let (is_interactive, persona) = match trimmed.as_str() {
        "a" | "auto" | "autonomous" => (false, "foreman"),
        "q" | "quit" | "n" | "no" => {
            writeln!(
                writer,
                "[{}] [GOVERNOR] [{}] User declined escalation. Facility IDLE.",
                timestamp(),
                global_id
            )?;
            return Ok(WorkerResult::UserDeclined);
        }
        _ => (true, "foreman"),
    };

    // Reset failure counter upon escalation approval
    if let Ok(mut pulse) = TaskPulse::read(cwd, &global_id)
        && let Some(ctx) = pulse.context.as_mut()
    {
        ctx.failure_count = 0;
        let _ = pulse.write(cwd, &global_id);
    }

    let task_path = cwd.join(format!(
        "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
        specification_id, task.blueprint, task.id
    ));
    if task_path.exists() {
        let _ = transition_task(
            &task_path,
            TaskStatus::Stuck,
            TaskStatus::InProgress,
            Some(AgentRole::Governor),
            Some(&global_id),
            None,
        );
    }

    let workspace_path = cwd.join("forge/_runtime/workspaces").join(&global_id);
    std::fs::create_dir_all(&workspace_path)?;

    let mode_str = if is_interactive {
        "INTERACTIVE"
    } else {
        "AUTONOMOUS"
    };
    let instruction = format!(
        "CRISIS DIALOGUE ({}): Task {} is STUCK due to repeated failures. Execute Crisis Triage Protocol.",
        mode_str, task.id
    );

    writeln!(
        writer,
        "[{}] [GOVERNOR] [{}] Spawning FOREMAN ({}) for STUCK task resolution...",
        timestamp(),
        global_id,
        mode_str
    )?;

    let mut config = SpawnConfig::new(cwd, &workspace_path, persona);
    config.task_id = Some(&task.id);
    config.global_id = Some(&global_id);
    config.specification_id = Some(specification_id);
    config.blueprint_id = Some(&task.blueprint);
    config.is_interactive = is_interactive;
    config.extra_instruction = Some(&instruction);

    spawn_agent(executor, config, shutdown_rx).await?;

    Ok(WorkerResult::Success)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::work::worker::MockExecutor;
    use std::io::Cursor;
    use tempfile::tempdir;
    use tokio::sync::watch;

    fn create_dummy_task() -> Task {
        Task {
            id: "T01".to_string(),
            blueprint: "B001".to_string(),
            specification: "S0001".to_string(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn should_escalate_stuck_task_interactively_with_i_option() {
        let temp = tempdir().unwrap();
        let executor = MockExecutor::new(true);
        let task = create_dummy_task();
        let mut writer = Vec::new();
        let mut reader = Cursor::new(b"i\n");
        let (_tx, shutdown_rx) = watch::channel(false);

        let result = escalate_stuck_task(
            &executor,
            temp.path(),
            &task,
            "S0001",
            &mut writer,
            &mut reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("Spawning FOREMAN (INTERACTIVE) for STUCK task resolution..."));
    }

    #[tokio::test]
    async fn should_escalate_stuck_task_autonomously_with_a_option() {
        let temp = tempdir().unwrap();
        let executor = MockExecutor::new(true);
        let task = create_dummy_task();
        let mut writer = Vec::new();
        let mut reader = Cursor::new(b"a\n");
        let (_tx, shutdown_rx) = watch::channel(false);

        let result = escalate_stuck_task(
            &executor,
            temp.path(),
            &task,
            "S0001",
            &mut writer,
            &mut reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("Spawning FOREMAN (AUTONOMOUS) for STUCK task resolution..."));
    }

    #[tokio::test]
    async fn should_decline_stuck_task_escalation_with_q_option() {
        let temp = tempdir().unwrap();
        let executor = MockExecutor::new(true);
        let task = create_dummy_task();
        let mut writer = Vec::new();
        let mut reader = Cursor::new(b"q\n");
        let (_tx, shutdown_rx) = watch::channel(false);

        let result = escalate_stuck_task(
            &executor,
            temp.path(),
            &task,
            "S0001",
            &mut writer,
            &mut reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("User declined escalation. Facility IDLE."));
    }

    #[tokio::test]
    async fn should_escalate_dead_letter_interactively_with_i_option() {
        let temp = tempdir().unwrap();
        let executor = MockExecutor::new(true);
        let task = create_dummy_task();
        let mut writer = Vec::new();
        let mut reader = Cursor::new(b"i\n");
        let (_tx, shutdown_rx) = watch::channel(false);

        let result = escalate_dead_letter(
            &executor,
            temp.path(),
            &task,
            "S0001",
            &mut writer,
            &mut reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("Spawning PLANNER (INTERACTIVE) for DEAD-LETTER resolution..."));
    }

    #[tokio::test]
    async fn should_escalate_dead_letter_autonomously_with_a_option() {
        let temp = tempdir().unwrap();
        let executor = MockExecutor::new(true);
        let task = create_dummy_task();
        let mut writer = Vec::new();
        let mut reader = Cursor::new(b"a\n");
        let (_tx, shutdown_rx) = watch::channel(false);

        let result = escalate_dead_letter(
            &executor,
            temp.path(),
            &task,
            "S0001",
            &mut writer,
            &mut reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::Success);
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("Spawning PLANNER (AUTONOMOUS) for DEAD-LETTER resolution..."));
    }

    #[tokio::test]
    async fn should_decline_dead_letter_escalation_with_q_option() {
        let temp = tempdir().unwrap();
        let executor = MockExecutor::new(true);
        let task = create_dummy_task();
        let mut writer = Vec::new();
        let mut reader = Cursor::new(b"q\n");
        let (_tx, shutdown_rx) = watch::channel(false);

        let result = escalate_dead_letter(
            &executor,
            temp.path(),
            &task,
            "S0001",
            &mut writer,
            &mut reader,
            shutdown_rx,
        )
        .await
        .unwrap();

        assert_eq!(result, WorkerResult::UserDeclined);
        let output = String::from_utf8_lossy(&writer);
        assert!(output.contains("User declined escalation. Facility IDLE."));
    }
}
