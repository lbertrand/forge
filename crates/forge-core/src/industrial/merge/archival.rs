use crate::registry::Task;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Performs a comprehensive archival sweep for a task, moving logs, pulse states,
/// and crisis reports into the local runtime archive.
/// Returns the path to the task's archive base directory.
pub fn perform_archival_sweep(
    cwd: &Path,
    _task: &Task,
    global_id: &str,
) -> Result<Option<PathBuf>> {
    if !global_id.contains('-') || global_id.split('-').count() < 3 {
        anyhow::bail!("Invalid Global ID for archival: {global_id}");
    }
    let archive_base = cwd.join("forge/_runtime/archives").join(global_id);
    let task_runtime_dir = cwd.join("forge/_runtime/tasks").join(global_id);

    let mut archived = false;

    if task_runtime_dir.is_dir() {
        if std::fs::read_dir(&task_runtime_dir)?.next().is_none() {
            let _ = std::fs::remove_dir_all(&task_runtime_dir);
            return Ok(None);
        }

        if let Some(parent) = archive_base.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Atomic move of the entire directory if possible, otherwise copy and remove
        if std::fs::rename(&task_runtime_dir, &archive_base).is_err() {
            std::fs::create_dir_all(&archive_base)?;
            for entry in std::fs::read_dir(&task_runtime_dir)? {
                let entry = entry?;
                let dest = archive_base.join(entry.file_name());
                std::fs::copy(entry.path(), dest)?;
            }
            // Cleanup runtime directory after archival
            let _ = std::fs::remove_dir_all(task_runtime_dir);
        }
        archived = true;
    }

    if archived {
        Ok(Some(archive_base))
    } else {
        Ok(None)
    }
}
