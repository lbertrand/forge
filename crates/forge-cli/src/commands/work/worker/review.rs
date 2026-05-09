use crate::commands::work::utils::timestamp;
use crate::commands::work::worker::{
    AgentExecutor, SpawnConfig, TaskPulsePaths, WorkerResult, handle_task_error, spawn_agent,
};
use anyhow::Result;
use forge_core::pure::task_machine::PulsePhase;
use forge_core::registry::{self, AgentRole, TaskPulse, TaskStatus};
use std::path::PathBuf;

use forge_core::workspace::WorkspaceManager;

#[allow(clippy::too_many_arguments)]
pub async fn process_review_task(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    blueprint_path: Option<PathBuf>,
    specification_path: Option<PathBuf>,
    vision_path: Option<PathBuf>,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    process_review_task_inner(
        executor,
        cwd,
        task,
        task_path,
        blueprint_path,
        specification_path,
        vision_path,
        tx,
        std::io::stdin(),
        shutdown_rx,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn process_review_task_inner<R: std::io::Read>(
    executor: &impl AgentExecutor,
    cwd: PathBuf,
    task: registry::Task,
    task_path: PathBuf,
    blueprint_path: Option<PathBuf>,
    specification_path: Option<PathBuf>,
    vision_path: Option<PathBuf>,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    reader: R,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<WorkerResult> {
    let spec_id = specification_path
        .as_ref()
        .and_then(|p| {
            let stem = p.file_stem()?.to_str()?;
            if stem == "specification" {
                let name = p.parent()?.file_name()?.to_str()?.to_string();
                Some(name)
            } else {
                Some(stem.split('_').next().unwrap_or(stem).to_string())
            }
        })
        .unwrap_or_else(|| "UNKNOWN".to_string());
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

    let mut line_reader = std::io::BufReader::new(reader);

    loop {
        let current_task = registry::read_task(paths.task_path)?;
        let pulse = TaskPulse::read(paths.cwd, &global_id)?;
        let role = pulse.context.as_ref().map(|c| c.phase.active_role());

        // Terminate if task is no longer in REVIEW status
        // OR if the phase has reached PROPOSED (Chief finished)
        if current_task.status != TaskStatus::Review
            || pulse
                .context
                .as_ref()
                .is_some_and(|c| c.phase == PulsePhase::Proposed)
        {
            return Ok(WorkerResult::Success);
        }

        // If in REVIEW status but no role assigned, default to FOREMAN for coordination
        let role = role.unwrap_or(AgentRole::Foreman);

        print!(
            "\n[{}] [GOVERNOR] [{}] Task is REVIEW. Spawn {}? (Y/n): ",
            timestamp(),
            paths.global_id,
            role
        );
        std::io::Write::flush(&mut std::io::stdout())?;

        let mut input = String::new();
        use std::io::BufRead;
        if line_reader.read_line(&mut input)? == 0 {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] End of input reached. Review pulse yielding.",
                timestamp(),
                paths.global_id
            ));
            return Ok(WorkerResult::UserDeclined);
        }
        let trimmed = input.trim().to_lowercase();
        if !trimmed.is_empty() && trimmed != "y" && trimmed != "yes" {
            let _ = tx.send(format!(
                "[{}] [GOVERNOR] [{}] User declined to spawn {}. Review pulse yielding.",
                timestamp(),
                paths.global_id,
                role
            ));
            return Ok(WorkerResult::UserDeclined);
        }

        let persona = match role {
            AgentRole::Chief => "chief",
            AgentRole::Foreman => "foreman",
            _ => "chief",
        };

        if let Err(e) = try_process_review_task(TaskProcessingContext {
            executor,
            paths,
            task: &current_task,
            tx: &tx,
            role,
            persona,
            global_id: &global_id,
            spec_id: &spec_id,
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
                return Ok(WorkerResult::Shutdown);
            }
            handle_task_error(
                executor,
                paths,
                e,
                &tx,
                persona,
                current_task.status,
                shutdown_rx.clone(),
            )
            .await?;
            return Ok(WorkerResult::Success);
        }

        // Check if task status has transitioned away from review
        let updated_task = registry::read_task(paths.task_path)?;
        let pulse = registry::TaskPulse::read(paths.cwd, &global_id)?;
        let next_role = pulse.context.as_ref().map(|c| c.phase.active_role());

        // Check if baton exists for next agent
        if next_role.is_none() || updated_task.status != TaskStatus::Review {
            return Ok(WorkerResult::Success);
        }
    }
}

struct TaskProcessingContext<'a, E: AgentExecutor> {
    executor: &'a E,
    paths: TaskPulsePaths<'a>,
    task: &'a registry::Task,
    tx: &'a tokio::sync::mpsc::UnboundedSender<String>,
    role: AgentRole,
    persona: &'a str,
    global_id: &'a str,
    spec_id: &'a str,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
}

async fn try_process_review_task<E: AgentExecutor>(
    ctx: TaskProcessingContext<'_, E>,
) -> Result<()> {
    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse START",
        timestamp(),
        ctx.paths.global_id
    ));

    spawn_agent(
        ctx.executor,
        SpawnConfig {
            project_root: ctx.paths.cwd,
            workspace_path: ctx.paths.workspace_path,
            task_id: ctx.paths.task_id,
            global_id: ctx.global_id,
            specification_id: ctx.spec_id,
            blueprint_id: &ctx.task.blueprint,
            persona_name: ctx.persona,

            extra_instruction: None,
            timeout_minutes: Some(120),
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

    // Handle routing based on PulsePhase (RE-47, S0015 T06)
    if let Some(context) = &updated_pulse.context {
        match context.phase {
            PulsePhase::Proposed => {
                let _ = ctx.tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Review APPROVED. Transitioning to APPROVED.",
                    timestamp(),
                    ctx.paths.global_id
                ));
                registry::transition_task(
                    ctx.paths.task_path,
                    updated_task.status,
                    TaskStatus::Approved,
                    Some(AgentRole::Governor),
                    Some(ctx.global_id),
                )?;
            }
            PulsePhase::ReworkRequired => {
                let _ = ctx.tx.send(format!(
                    "[{}] [GOVERNOR] [{}] Review REJECTED. Transitioning to READY for rework.",
                    timestamp(),
                    ctx.paths.global_id
                ));
                registry::transition_task(
                    ctx.paths.task_path,
                    updated_task.status,
                    TaskStatus::Ready,
                    Some(AgentRole::Governor),
                    Some(ctx.global_id),
                )?;
            }
            _ => {}
        }
    }

    let updated_task = registry::read_task(ctx.paths.task_path)?;
    let baton_passed = if let Some(context) = &updated_pulse.context {
        context.phase.active_role() != ctx.role || updated_task.status != TaskStatus::Review
    } else {
        false
    };

    if updated_task.status == TaskStatus::Review && !baton_passed {
        anyhow::bail!("Review pulse incomplete: baton was not passed.");
    }

    // Re-read pulse before final write to ensure we don't overwrite status changes
    let updated_pulse = registry::TaskPulse::read(ctx.paths.cwd, ctx.global_id)?;

    let _ = ctx.tx.send(format!(
        "[{}] [GOVERNOR] [{}] Review pulse FINISHED (New Status: {}). Awaiting Director Approval.",
        timestamp(),
        ctx.paths.global_id,
        updated_task.status
    ));

    updated_pulse.write(ctx.paths.cwd, ctx.global_id)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::work::worker::MockExecutor;
    use forge_core::registry::{Task, write_task};
    use tempfile::tempdir;
    use tokio::sync::mpsc;
    use tokio::sync::watch;

    fn setup_minimal_repo(path: &std::path::Path) {
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .arg("init")
            .output()
            .unwrap();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.email", "test@example.com"])
            .output()
            .unwrap();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["config", "user.name", "Test User"])
            .output()
            .unwrap();
        std::fs::write(path.join("initial.txt"), "init").unwrap();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .arg("add")
            .arg(".")
            .output()
            .unwrap();
        let _ = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["commit", "-m", "initial"])
            .output()
            .unwrap();
        std::fs::create_dir_all(path.join("forge/registry/specifications/S1/blueprints/B1/tasks"))
            .unwrap();
        std::fs::create_dir_all(
            path.join("forge/registry/specifications/S123/blueprints/B1/tasks"),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn test_try_process_review_task_approved() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task_id = "T1";
        let bp_id = "B1";
        let spec_id = "S1";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
        let task_path = path.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
            spec_id, bp_id, task_id
        ));

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        // Use Pending for initial write to satisfy registry constraints if any
        let mut t_disk = task.clone();
        t_disk.status = TaskStatus::Pending;
        write_task(&task_path, &t_disk, None).unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, &global_id).unwrap();

        let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
        std::fs::create_dir_all(&ws_path).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (_sh_tx, sh_rx) = watch::channel(false);

        let executor = MockExecutor::new(true).with_side_effect({
            let path = path.clone();
            let g_id = global_id.clone();
            move |_| {
                let mut pulse = TaskPulse::read(&path, &g_id).unwrap();
                let mut context = pulse.context.unwrap();
                context.phase = PulsePhase::Proposed;
                pulse.context = Some(context);
                pulse.write(&path, &g_id).unwrap();
            }
        });

        let paths = TaskPulsePaths {
            cwd: &path,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
            workspace_path: &ws_path,
        };

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Foreman,
            persona: "foreman",
            global_id: &global_id,
            spec_id: "S1",
            shutdown_rx: sh_rx,
        };

        try_process_review_task(ctx).await.unwrap();

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Approved);
    }

    #[tokio::test]
    async fn test_try_process_review_task_rework() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task_id = "T1";
        let bp_id = "B1";
        let spec_id = "S1";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
        let task_path = path.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
            spec_id, bp_id, task_id
        ));

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let mut t_disk = task.clone();
        t_disk.status = TaskStatus::Pending;
        write_task(&task_path, &t_disk, None).unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, &global_id).unwrap();

        let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
        std::fs::create_dir_all(&ws_path).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (_sh_tx, sh_rx) = watch::channel(false);

        let executor = MockExecutor::new(true).with_side_effect({
            let path = path.clone();
            let g_id = global_id.clone();
            move |_| {
                let mut pulse = TaskPulse::read(&path, &g_id).unwrap();
                let mut context = pulse.context.unwrap();
                context.phase = PulsePhase::ReworkRequired;
                pulse.context = Some(context);
                pulse.write(&path, &g_id).unwrap();
            }
        });

        let paths = TaskPulsePaths {
            cwd: &path,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
            workspace_path: &ws_path,
        };

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Foreman,
            persona: "foreman",
            global_id: &global_id,
            spec_id: "S1",
            shutdown_rx: sh_rx,
        };

        try_process_review_task(ctx).await.unwrap();

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::Ready);
    }

    #[tokio::test]
    async fn test_try_process_review_task_impossible() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task_id = "T1";
        let bp_id = "B1";
        let spec_id = "S1";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
        let task_path = path.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
            spec_id, bp_id, task_id
        ));

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let mut t_disk = task.clone();
        t_disk.status = TaskStatus::Pending;
        write_task(&task_path, &t_disk, None).unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, &global_id).unwrap();

        let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
        std::fs::create_dir_all(&ws_path).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (_sh_tx, sh_rx) = watch::channel(false);

        let executor = MockExecutor::new(true).with_side_effect({
            let path = path.clone();
            let g_id = global_id.clone();
            move |_| {
                let entry = forge_core::registry::pulse::FindingLogEntry {
                    timestamp_secs: 123,
                    agent: "inspector".to_string(),
                    entry_type: forge_core::registry::pulse::FindingType::Verdict,
                    details: "Impossible".to_string(),
                    verdict: Some("LOGICALLY_IMPOSSIBLE".to_string()),
                    data: None,
                    extra: Default::default(),
                };
                TaskPulse::append_finding(&path, &g_id, entry).unwrap();
            }
        });

        let paths = TaskPulsePaths {
            cwd: &path,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
            workspace_path: &ws_path,
        };

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Foreman,
            persona: "foreman",
            global_id: &global_id,
            spec_id: "S1",
            shutdown_rx: sh_rx,
        };

        try_process_review_task(ctx).await.unwrap();

        let updated_task = registry::read_task(&task_path).unwrap();
        assert_eq!(updated_task.status, TaskStatus::DeadLetter);
    }

    #[tokio::test]
    async fn test_process_review_task_user_declined() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            specification: "S1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let global_id = "S1-B1-T1";
        let task_path = path.join("forge/registry/specifications/S1/blueprints/B1/tasks/T1.md");
        write_task(&task_path, &task, None).unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, global_id).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (_sh_tx, sh_rx) = watch::channel(false);
        let executor = MockExecutor::new(true);

        // User says "n"
        let reader = std::io::Cursor::new(b"n\n");

        let res = process_review_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            None,
            None,
            None,
            tx,
            reader,
            sh_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::UserDeclined);
    }

    #[tokio::test]
    async fn test_process_review_task_shutdown() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            specification: "S1".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let global_id = "S1-B1-T1";
        let task_path = path.join("forge/registry/specifications/S1/blueprints/B1/tasks/T1.md");
        write_task(&task_path, &task, None).unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, global_id).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (sh_tx, sh_rx) = watch::channel(false);

        let executor = MockExecutor::new(true).with_side_effect(move |_| {
            let _ = sh_tx.send(true);
        });

        let reader = std::io::Cursor::new(b"y\n");

        let res = process_review_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            None,
            None,
            None,
            tx,
            reader,
            sh_rx,
        )
        .await
        .unwrap();

        assert_eq!(res, WorkerResult::Shutdown);
    }

    #[tokio::test]
    async fn test_process_review_task_spec_id_fallbacks() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task = Task {
            id: "T1".to_string(),
            blueprint: "B1".to_string(),
            specification: "S123".to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        let global_id = "S123-B1-T1";
        let task_path = path.join("forge/registry/specifications/S123/blueprints/B1/tasks/T1.md");
        write_task(&task_path, &task, None).unwrap();

        let spec_path = path.join("forge/registry/specifications/S123/specification.md");
        std::fs::create_dir_all(spec_path.parent().unwrap()).unwrap();
        std::fs::write(&spec_path, "# S123").unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, global_id).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (_sh_tx, sh_rx) = watch::channel(false);
        let executor = MockExecutor::new(true).with_side_effect({
            let path = path.clone();
            let g_id = global_id;
            move |_| {
                let mut pulse = TaskPulse::read(&path, g_id).unwrap();
                let mut context = pulse.context.unwrap();
                context.phase = PulsePhase::Proposed;
                pulse.context = Some(context);
                pulse.write(&path, g_id).unwrap();
            }
        });

        let reader = std::io::Cursor::new(b"y\n");

        // Test "specification.md" path
        let res = process_review_task_inner(
            &executor,
            path.clone(),
            task.clone(),
            task_path.clone(),
            None,
            Some(spec_path),
            None,
            tx.clone(),
            reader,
            sh_rx.clone(),
        )
        .await
        .unwrap();
        assert_eq!(res, WorkerResult::Success);

        // Test named spec file path "S456_something.md"
        let spec_path_named = path.join("S456_something.md");
        std::fs::write(&spec_path_named, "# S456").unwrap();
        let reader = std::io::Cursor::new(b"y\n");
        let res = process_review_task_inner(
            &executor,
            path.clone(),
            task,
            task_path,
            None,
            Some(spec_path_named),
            None,
            tx,
            reader,
            sh_rx,
        )
        .await
        .unwrap();
        assert_eq!(res, WorkerResult::Success);
    }

    #[tokio::test]
    async fn test_try_process_review_task_baton_fail() {
        let temp = tempdir().unwrap();
        let path = temp.path().to_path_buf();
        setup_minimal_repo(&path);

        let task_id = "T1";
        let bp_id = "B1";
        let spec_id = "S1";
        let global_id = format!("{}-{}-{}", spec_id, bp_id, task_id);
        let task_path = path.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/tasks/{}.md",
            spec_id, bp_id, task_id
        ));

        let task = Task {
            id: task_id.to_string(),
            blueprint: bp_id.to_string(),
            specification: spec_id.to_string(),
            status: TaskStatus::Review,
            ..Default::default()
        };
        write_task(&task_path, &task, None).unwrap();

        let pulse = TaskPulse {
            context: Some(forge_core::registry::PulseContext {
                phase: PulsePhase::Review,
                status: Some(TaskStatus::Review),
                ..Default::default()
            }),
            ..Default::default()
        };
        pulse.write(&path, &global_id).unwrap();

        let ws_path = path.join(format!("forge/.runtime/workspaces/{}", global_id));
        std::fs::create_dir_all(&ws_path).unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let (_sh_tx, sh_rx) = watch::channel(false);

        let executor = MockExecutor::new(true); // No side effect, baton will not be passed

        let paths = TaskPulsePaths {
            cwd: &path,
            task_id,
            global_id: &global_id,
            task_path: &task_path,
            blueprint_path: None,
            specification_path: None,
            vision_path: None,
            workspace_path: &ws_path,
        };

        let ctx = TaskProcessingContext {
            executor: &executor,
            paths,
            task: &task,
            tx: &tx,
            role: AgentRole::Chief,
            persona: "chief",
            global_id: &global_id,
            spec_id: "S1",
            shutdown_rx: sh_rx,
        };

        let res = try_process_review_task(ctx).await;
        assert!(res.is_err());
        assert!(
            res.unwrap_err()
                .to_string()
                .contains("baton was not passed")
        );
    }
}
