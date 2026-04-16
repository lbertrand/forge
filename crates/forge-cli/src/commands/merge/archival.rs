use anyhow::Result;
use forge_core::registry::Task;
use std::path::{Path, PathBuf};

/// Performs a comprehensive archival sweep for a task, moving logs, pulse states,
/// and crisis reports into the permanent archive.
/// Returns the path to the task's archive base directory.
pub fn perform_archival_sweep(cwd: &Path, _task: &Task, global_id: &str) -> Result<PathBuf> {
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

    let task_runtime_dir = cwd.join("forge/.runtime/tasks").join(global_id);

    if task_runtime_dir.is_dir() {
        for entry in std::fs::read_dir(&task_runtime_dir)? {
            let entry = entry?;
            let dest = archive_base.join(entry.file_name());
            std::fs::copy(entry.path(), dest)?;
        }
        // Cleanup runtime directory after archival
        let _ = std::fs::remove_dir_all(task_runtime_dir);
    }

    Ok(archive_base)
}
