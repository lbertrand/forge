use anyhow::Result;
use forge_core::registry::{Task, TaskPulse};
use std::path::{Path, PathBuf};

/// Performs a comprehensive archival sweep for a task, moving logs, pulse states,
/// and crisis reports into the permanent archive.
/// Returns the path to the task's archive base directory.
pub fn perform_archival_sweep(cwd: &Path, _task: &Task, global_id: &str) -> Result<PathBuf> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(global_id);

    let parts: Vec<&str> = global_id.split('-').collect();
    if parts.len() < 3 {
        anyhow::bail!("Invalid Global ID for archival: {}", global_id);
    }
    let (spec_id, bp_id, task_id) = (parts[0], parts[1], parts[2]);

    let archive_base = cwd
        .join("forge/archives/specifications")
        .join(spec_id)
        .join("blueprints")
        .join(bp_id)
        .join("tasks")
        .join(task_id);
    std::fs::create_dir_all(&archive_base)?;

    // 1. Archive audit.log entries for this task (if the workspace has a partial one)
    let audit_log = workspace_path.join("forge/.runtime/audit/audit.log");
    if audit_log.exists() {
        std::fs::copy(&audit_log, archive_base.join("audit.log"))?;
    }

    // 2. Archive Crisis Reports (Workspace & Root)
    let archive_crisis = archive_base.join("crisis");
    std::fs::create_dir_all(&archive_crisis)?;

    // 2a. From workspace
    let workspace_crisis = workspace_path.join("forge/.runtime/crisis");
    if workspace_crisis.is_dir() {
        for entry in std::fs::read_dir(workspace_crisis)? {
            let entry = entry?;
            std::fs::copy(entry.path(), archive_crisis.join(entry.file_name()))?;
        }
    }

    // 2b. From project root (JSON-Exclusive model)
    let root_crisis = cwd
        .join("forge/.runtime/crisis")
        .join(format!("{}.json", global_id));
    if root_crisis.exists() {
        std::fs::copy(
            &root_crisis,
            archive_crisis.join(format!("{}.json", global_id)),
        )?;
        let _ = std::fs::remove_file(root_crisis);
    }

    // 3. Archive Agent Logs (now in forge/.runtime/audit)
    let workspace_audit = workspace_path.join("forge/.runtime/audit");
    if workspace_audit.is_dir() {
        for entry in std::fs::read_dir(&workspace_audit)? {
            let entry = entry?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with("agent_") && name_str.ends_with(".log") {
                std::fs::copy(entry.path(), archive_base.join(name))?;
            }
        }
    }

    // 4. Archive Post-Pulse Reflection
    let reflection = workspace_path.join("forge/.runtime/reflection.md");
    if reflection.exists() {
        std::fs::copy(&reflection, archive_base.join("reflection.md"))?;
    }

    // 5. Archive final pulse state itself for full traceability
    let pulse_json = cwd
        .join("forge/.runtime/tasks")
        .join(global_id)
        .join("pulse.json");

    if pulse_json.exists() {
        std::fs::copy(&pulse_json, archive_base.join("pulse.json"))?;
        let _ = TaskPulse::delete(cwd, global_id);
    }

    Ok(archive_base)
}
