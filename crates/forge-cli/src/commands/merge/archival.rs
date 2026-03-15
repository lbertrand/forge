use anyhow::Result;
use forge_core::registry::Task;
use std::path::Path;

pub fn perform_archival_sweep(cwd: &Path, task: &Task) -> Result<()> {
    let workspace_path = cwd.join("forge/.runtime/workspaces").join(&task.id);
    let archive_base = cwd
        .join("forge/archives")
        .join(&task.blueprint)
        .join(&task.id);
    std::fs::create_dir_all(&archive_base)?;

    // 1. Archive audit.log entries for this task
    let audit_log = workspace_path.join("forge/audit.log");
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

    // 3. Archive Post-Pulse Reflection
    let reflection = workspace_path.join("forge/.runtime/reflection.md");
    if reflection.exists() {
        std::fs::copy(&reflection, archive_base.join("reflection.md"))?;
    }

    Ok(())
}
