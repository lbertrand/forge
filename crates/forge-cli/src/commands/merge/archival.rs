use anyhow::Result;
use forge_core::registry::{Task, TaskPulse};
use std::path::Path;

pub fn perform_archival_sweep(cwd: &Path, task: &Task) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    let archive_base = cwd
        .join("forge/archives")
        .join(&task.blueprint)
        .join(&task.id);
    std::fs::create_dir_all(&archive_base)?;

    // 1. Archive audit.log entries for this task (if the workspace has a partial one)
    let audit_log = workspace_path.join("forge/.runtime/audit/audit.log");
    if audit_log.exists() {
        std::fs::copy(&audit_log, archive_base.join("audit.log"))?;
    }

    // 2. Archive Crisis Dashboards
    let crisis_dir = workspace_path.join("forge/.runtime/crisis");
    if crisis_dir.is_dir() {
        let archive_crisis = archive_base.join("crisis");
        std::fs::create_dir_all(&archive_crisis)?;
        for entry in std::fs::read_dir(crisis_dir)? {
            let entry = entry?;
            std::fs::copy(entry.path(), archive_crisis.join(entry.file_name()))?;
        }
    }

    // 3. Archive Agent Logs
    if workspace_path.is_dir() {
        for entry in std::fs::read_dir(&workspace_path)? {
            let entry = entry?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with("agent_") && name_str.ends_with(".log") {
                std::fs::copy(entry.path(), archive_base.join(name))?;
            }
        }
    }

    // 4. Archive Post-Pulse Reflection (from Pulse State)
    // We also archive the final pulse state itself for full traceability
    let pulse_path = cwd.join("forge/.runtime/pulses").join(format!("{}.json", task.id));
    if pulse_path.exists() {
        std::fs::copy(&pulse_path, archive_base.join("pulse.json"))?;
        // Deleting the pulse file after archival
        let _ = TaskPulse::delete(cwd, &task.id);
    }

    Ok(())
}
