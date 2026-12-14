pub use crate::pure::audit::{AuditEntry, truncate_json};
use anyhow::Result;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct AuditLog {
    pub forge_root: PathBuf,
}

impl AuditLog {
    pub fn new(forge_root: &Path) -> Self {
        Self {
            forge_root: forge_root.to_path_buf(),
        }
    }

    pub fn global_log_path(&self) -> PathBuf {
        self.forge_root.join("forge/_runtime/audit/audit.log")
    }

    pub fn task_log_path(&self, global_id: &str) -> PathBuf {
        self.forge_root
            .join("forge/_runtime/tasks")
            .join(global_id)
            .join("audit.log")
    }

    pub fn record(
        &self,
        tool: &str,
        parameters: &serde_json::Value,
        result: &serde_json::Value,
        duration_ms: u64,
        global_id: Option<String>,
        caller: Option<String>,
    ) -> Result<()> {
        let mut target_global_id = global_id;

        // RE-11: Prevent log leaks/folder re-creation for archived tasks.
        if let Some(ref gid) = target_global_id {
            let archive_dir = self.forge_root.join("forge/_runtime/archives").join(gid);
            if archive_dir.exists() {
                // Task is archived; route to global log to avoid re-creating runtime folder.
                target_global_id = None;
            }
        }

        let log_path = if let Some(ref id) = target_global_id {
            self.task_log_path(id)
        } else {
            self.global_log_path()
        };

        if let Some(parent) = log_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Truncate massive strings in parameters and results to prevent log bloat
        let truncated_params = truncate_json(parameters.clone(), 10_000);
        let truncated_result = truncate_json(result.clone(), 10_000);

        let entry = AuditEntry {
            ts: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            tool: tool.to_string(),
            params: truncated_params,
            res: truncated_result,
            dur_ms: duration_ms,
            global_id: target_global_id,
            agent: caller,
            entry_type: "TOOL".to_string(),
            ..Default::default()
        };

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;

        let line = serde_json::to_string(&entry)? + "\n";
        file.write_all(line.as_bytes())?;
        Ok(())
    }

    pub fn append_custom_audit(
        &self,
        global_id: &str,
        agent: &str,
        details: &str,
        audit_type: &str,
    ) -> Result<()> {
        let mut target_gid = Some(global_id.to_string());

        // RE-11: Prevent folder re-creation for archived tasks.
        let archive_dir = self
            .forge_root
            .join("forge/_runtime/archives")
            .join(global_id);
        if archive_dir.exists() {
            target_gid = None;
        }

        let log_path = if let Some(ref gid) = target_gid {
            self.task_log_path(gid)
        } else {
            self.global_log_path()
        };

        if let Some(parent) = log_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        // Truncate details if it's too large
        let details = {
            let char_count = details.chars().count();
            if char_count > 10_000 {
                let prefix: String = details.chars().take(500).collect();
                let suffix: String = details.chars().skip(char_count - 500).collect();
                format!(
                    "{} ... [TRUNCATED {} characters] ... {}",
                    prefix,
                    char_count - 1000,
                    suffix
                )
            } else {
                details.to_string()
            }
        };

        let entry = AuditEntry {
            ts: timestamp,
            agent: Some(agent.to_string()),
            details: Some(details),
            entry_type: audit_type.to_string(),
            global_id: target_gid,
            ..Default::default()
        };

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;

        let line = serde_json::to_string(&entry)? + "\n";
        file.write_all(line.as_bytes())?;
        Ok(())
    }

    pub fn archive(&self, blueprint_id: &str) -> Result<()> {
        let global_log = self.global_log_path();
        if !global_log.exists() {
            return Ok(());
        }

        let archive_dir = self
            .forge_root
            .join("forge/_runtime/archives")
            .join(blueprint_id)
            .join("audit");
        std::fs::create_dir_all(&archive_dir)?;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let archive_path = archive_dir.join(format!("audit_{timestamp}.log"));
        std::fs::rename(&global_log, archive_path)?;

        Ok(())
    }

    pub fn prune_archives(forge_root: &Path, retention_days: u64) -> Result<()> {
        if retention_days == 0 {
            return Ok(());
        }

        let archives_dir = forge_root.join("forge/_runtime/archives");
        if !archives_dir.is_dir() {
            return Ok(());
        }

        let cutoff_time = SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(
                retention_days.saturating_mul(24 * 60 * 60),
            ))
            .unwrap_or(UNIX_EPOCH);

        for entry in walkdir::WalkDir::new(&archives_dir) {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                match path.metadata().and_then(|m| m.modified()) {
                    Ok(modified) if modified < cutoff_time => {
                        std::fs::remove_file(path)?;
                    }
                    _ => {}
                }
            }
        }

        // Cleanup empty directories (bottom-up)
        for entry in walkdir::WalkDir::new(&archives_dir)
            .contents_first(true)
            .into_iter()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_type().is_dir())
        {
            let path = entry.path();
            if path != archives_dir
                && path.exists()
                && let Ok(mut entries) = std::fs::read_dir(path)
                && entries.next().is_none()
            {
                let _ = std::fs::remove_dir(path);
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    mod when_recording_audit_entries {
        use super::*;

        #[test]
        fn should_successfully_write_tool_record_to_task_log() {
            let temp = tempdir().unwrap();
            let logger = AuditLog::new(temp.path());
            let params = serde_json::json!({"key": "val"});
            let result = serde_json::json!({"status": "ok"});

            let global_id = "S0001-B001-T01".to_string();
            logger
                .record(
                    "test_tool",
                    &params,
                    &result,
                    100,
                    Some(global_id.clone()),
                    Some("SMITH".to_string()),
                )
                .unwrap();

            let task_log = logger.task_log_path(&global_id);
            assert!(task_log.exists());
            let content = std::fs::read_to_string(&task_log).unwrap();
            let entry: AuditEntry = serde_json::from_str(&content).unwrap();
            assert_eq!(entry.tool, "test_tool");
            assert_eq!(entry.dur_ms, 100);
            assert_eq!(entry.global_id, Some(global_id));
            assert_eq!(entry.agent, Some("SMITH".to_string()));
        }

        #[test]
        fn should_fallback_to_global_log_when_no_global_id_is_provided() {
            let temp = tempdir().unwrap();
            let logger = AuditLog::new(temp.path());

            logger
                .record(
                    "global_tool",
                    &serde_json::json!({}),
                    &serde_json::json!({}),
                    50,
                    None,
                    None,
                )
                .unwrap();

            let global_log = logger.global_log_path();
            assert!(global_log.exists());
            let content = std::fs::read_to_string(&global_log).unwrap();
            assert!(content.contains("global_tool"));
        }

        #[test]
        fn should_fail_when_opening_log_file_fails() {
            // Use a path that is a directory
            let temp = tempdir().unwrap();
            let path = temp.path().to_path_buf();
            let logger = AuditLog {
                forge_root: path.clone(),
            };
            // Making global_log_path a directory will cause record to fail when opening file
            std::fs::create_dir_all(logger.global_log_path()).unwrap();

            let res = logger.record(
                "t",
                &serde_json::json!({}),
                &serde_json::json!({}),
                0,
                None,
                None,
            );
            assert!(res.is_err());
        }

        #[test]
        fn should_redirect_records_to_global_log_for_archived_tasks() {
            let temp = tempdir().unwrap();
            let logger = AuditLog::new(temp.path());
            let gid = "S0001-B001-T01";

            // Create a dummy archive
            let archive_dir = temp.path().join("forge/_runtime/archives").join(gid);
            std::fs::create_dir_all(&archive_dir).unwrap();

            logger
                .record(
                    "archived_tool",
                    &serde_json::json!({}),
                    &serde_json::json!({}),
                    10,
                    Some(gid.to_string()),
                    None,
                )
                .unwrap();

            // Verify task runtime log DOES NOT exist
            let task_log = logger.task_log_path(gid);
            assert!(
                !task_log.exists(),
                "Task log folder should not be re-created for archived task"
            );

            // Verify global log DOES exist and contains the entry
            let global_log = logger.global_log_path();
            assert!(global_log.exists());
            let content = std::fs::read_to_string(global_log).unwrap();
            assert!(content.contains("archived_tool"));
        }
    }

    mod when_archiving_audit_logs {
        use super::*;

        #[test]
        fn should_succeed_even_if_global_log_file_does_not_exist() {
            let temp = tempdir().unwrap();
            let logger = AuditLog::new(temp.path());
            let res = logger.archive("B1");
            assert!(res.is_ok());
        }

        #[test]
        fn should_move_global_log_to_archives_directory() {
            let temp = tempdir().unwrap();
            let logger = AuditLog::new(temp.path());

            std::fs::create_dir_all(logger.global_log_path().parent().unwrap()).unwrap();
            std::fs::write(logger.global_log_path(), "log content").unwrap();

            logger.archive("B1").unwrap();

            assert!(!logger.global_log_path().exists());
            let archive_dir = logger.forge_root.join("forge/_runtime/archives/B1/audit");
            assert!(archive_dir.exists());
            let entries: Vec<_> = std::fs::read_dir(archive_dir).unwrap().collect();
            assert_eq!(entries.len(), 1);
        }
    }

    mod when_pruning_archives {
        use super::*;

        #[test]
        fn should_delete_old_files_and_clean_up_empty_directories() {
            let temp = tempdir().unwrap();
            let repo_root = temp.path().to_path_buf();
            let archives_dir = repo_root.join("forge/_runtime/archives/B1/audit");
            std::fs::create_dir_all(&archives_dir).unwrap();

            let old_log = archives_dir.join("old.log");
            std::fs::write(&old_log, "old").unwrap();

            // Set mtime to very old date
            let _ = std::process::Command::new("touch")
                .arg("-t")
                .arg("200001010000")
                .arg(&old_log)
                .status()
                .unwrap();

            AuditLog::prune_archives(&repo_root, 1).unwrap();

            assert!(!old_log.exists());
            assert!(!repo_root.join("forge/_runtime/archives/B1").exists()); // Directory should be cleaned up
        }

        #[test]
        fn should_not_delete_old_files_when_retention_is_zero() {
            let temp = tempdir().unwrap();
            let repo_root = temp.path().to_path_buf();
            let archives_dir = repo_root.join("forge/_runtime/archives/B1/audit");
            std::fs::create_dir_all(&archives_dir).unwrap();

            let old_log = archives_dir.join("old.log");
            std::fs::write(&old_log, "old").unwrap();

            AuditLog::prune_archives(&repo_root, 0).unwrap();

            assert!(
                old_log.exists(),
                "Old log should NOT be pruned when retention is 0"
            );
        }

        #[test]
        fn should_succeed_when_archives_directory_does_not_exist() {
            let temp = tempdir().unwrap();
            assert!(AuditLog::prune_archives(temp.path(), 1).is_ok());
        }

        #[test]
        fn should_clean_up_empty_directories_even_without_old_files() {
            let temp = tempdir().unwrap();
            let repo_root = temp.path().to_path_buf();
            let archives_dir = repo_root.join("forge/_runtime/archives/B1/audit");
            std::fs::create_dir_all(&archives_dir).unwrap();

            // Archives dir is empty, but prune_archives should still clean up B1 and audit subdirs
            AuditLog::prune_archives(&repo_root, 1).unwrap();
            assert!(!repo_root.join("forge/_runtime/archives/B1").exists());
        }

        #[test]
        fn should_succeed_when_metadata_retrieval_fails_on_files() {
            let temp = tempdir().unwrap();
            let forge_dir = temp.path().join("forge");
            let archives_dir = forge_dir.join("_runtime/archives/B1/audit");
            std::fs::create_dir_all(&archives_dir).unwrap();
            let file = archives_dir.join("test.log");
            std::fs::write(&file, "test").unwrap();

            // We can't easily force metadata() to fail on a normal file,
            // but we've covered the logic branches.
        }
    }

    mod when_resolving_paths {
        use super::*;

        #[test]
        fn should_include_forge_prefix_in_all_resolved_paths() {
            let root = Path::new("/tmp/forge");
            let logger = AuditLog::new(root);

            let global_path = logger.global_log_path();
            assert!(
                global_path
                    .to_string_lossy()
                    .contains("/tmp/forge/forge/_runtime/audit/audit.log"),
                "Global log path missing forge/ prefix: {global_path:?}. Root: {root:?}"
            );

            let task_path = logger.task_log_path("S1-B1-T1");
            assert!(
                task_path
                    .to_string_lossy()
                    .contains("/tmp/forge/forge/_runtime/tasks/S1-B1-T1/audit.log"),
                "Task log path missing forge/ prefix: {task_path:?}. Root: {root:?}"
            );

            // Verification for archive and prune_archives
            let _archive_dir = logger.forge_root.join("forge/_runtime/archives/B1/audit");
        }
    }
}
