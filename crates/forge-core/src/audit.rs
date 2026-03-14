use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Debug)]
pub struct AuditEntry {
    pub timestamp_secs: u64,
    pub tool: String,
    pub parameters: serde_json::Value,
    pub result: serde_json::Value,
    pub duration_ms: u64,
}

pub struct AuditLog {
    log_path: PathBuf,
}

impl AuditLog {
    pub fn new<P: AsRef<Path>>(forge_dir: P) -> Self {
        let audit_dir = forge_dir.as_ref().join(".runtime/audit");
        Self {
            log_path: audit_dir.join("audit.log"),
        }
    }

    pub fn record(
        &self,
        tool: &str,
        parameters: &serde_json::Value,
        result: &serde_json::Value,
        duration_ms: u64,
    ) -> Result<()> {
        let timestamp_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        #[derive(Serialize)]
        struct AuditEntryRef<'a> {
            timestamp_secs: u64,
            tool: &'a str,
            parameters: &'a serde_json::Value,
            result: &'a serde_json::Value,
            duration_ms: u64,
        }

        let entry = AuditEntryRef {
            timestamp_secs,
            tool,
            parameters,
            result,
            duration_ms,
        };

        if let Some(parent) = self.log_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)?;

        let line = serde_json::to_string(&entry)?;
        writeln!(file, "{}", line)?;

        Ok(())
    }

    pub fn archive(&self, blueprint_id: &str) -> Result<()> {
        let audit_dir = self
            .log_path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Audit log directory not found"))?;
        if !audit_dir.exists() {
            return Ok(());
        }

        let forge_dir = audit_dir
            .parent()
            .and_then(|p| p.parent())
            .ok_or_else(|| anyhow::anyhow!("Forge directory not found"))?;
        let archive_base = forge_dir.join("archives").join(blueprint_id).join("audit");
        std::fs::create_dir_all(&archive_base)?;

        for entry in std::fs::read_dir(audit_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                let dest = archive_base.join(path.file_name().unwrap());
                std::fs::rename(&path, &dest)?;
            }
        }

        // Clean up empty audit directory
        if std::fs::read_dir(audit_dir)?.count() == 0 {
            std::fs::remove_dir(audit_dir)?;
        }

        Ok(())
    }

    pub fn prune_archives(forge_root: &Path, retention_days: u64) -> Result<()> {
        if retention_days == 0 {
            return Ok(());
        }

        let archives_dir = forge_root.join("archives");
        if !archives_dir.exists() {
            return Ok(());
        }

        let cutoff_time = SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(
                retention_days * 24 * 60 * 60,
            ))
            .unwrap_or(UNIX_EPOCH);

        for entry in std::fs::read_dir(archives_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                // path is archives/Bxxxx
                let audit_dir = path.join("audit");
                if audit_dir.exists() && audit_dir.is_dir() {
                    for log_entry in std::fs::read_dir(&audit_dir)? {
                        let log_entry = log_entry?;
                        let log_path = log_entry.path();
                        if log_path.is_file() {
                            match log_path.metadata().and_then(|m| m.modified()) {
                                Ok(modified) if modified < cutoff_time => {
                                    std::fs::remove_file(log_path)?;
                                }
                                _ => {}
                            }
                        }
                    }
                    // Clean up empty audit directory if empty
                    if std::fs::read_dir(&audit_dir)?.count() == 0 {
                        std::fs::remove_dir(&audit_dir)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_record_audit_entry() {
        let forge_dir = tempdir().unwrap();
        let logger = AuditLog::new(forge_dir.path());

        let tool = "test_tool";
        let params = serde_json::json!({"arg1": "val1"});
        let res = serde_json::json!({"status": "ok"});
        let duration = 42;

        logger.record(tool, &params, &res, duration).unwrap();

        let log_path = forge_dir.path().join(".runtime/audit/audit.log");
        assert!(
            log_path.exists(),
            "Audit log should exist at {:?}",
            log_path
        );

        let log_content = fs::read_to_string(log_path).unwrap();
        let entry: AuditEntry = serde_json::from_str(log_content.trim()).unwrap();

        assert_eq!(entry.tool, tool);
        assert_eq!(entry.parameters, params);
        assert_eq!(entry.result, res);
        assert_eq!(entry.duration_ms, duration);
        assert!(entry.timestamp_secs > 0);
    }

    #[test]
    fn test_record_audit_entry_fail() {
        let temp = tempdir().unwrap();
        let forge_dir = temp.path().join("forge");
        // Create a file where the .runtime/audit directory should be to force create_dir_all failure
        fs::create_dir_all(&forge_dir).unwrap();
        fs::write(forge_dir.join(".runtime"), "not a directory").unwrap();

        let logger = AuditLog::new(&forge_dir);
        let res = logger.record("tool", &serde_json::json!({}), &serde_json::json!({}), 0);
        assert!(res.is_err());
    }

    #[test]
    fn test_archive_missing_dir() {
        let temp = tempdir().unwrap();
        // AuditLog points to forge/.runtime/audit/audit.log by default
        let logger = AuditLog::new(temp.path());
        // Directory doesn't exist yet
        let res = logger.archive("B1");
        assert!(res.is_ok());
    }

    #[test]
    fn test_archive_error_paths() {
        // Path with no parent directory component
        let logger = AuditLog { log_path: PathBuf::from("/") };
        assert!(logger.archive("B1").is_err());
    }

    #[test]
    fn test_archive_audit_log() {
        let forge_dir = tempdir().unwrap();
        let logger = AuditLog::new(forge_dir.path());

        // 1. Create multiple audit files
        logger
            .record("tool1", &serde_json::json!({}), &serde_json::json!({}), 10)
            .unwrap();

        let extra_log = forge_dir.path().join(".runtime/audit/extra.log");
        fs::write(&extra_log, "extra log content").unwrap();

        // 2. Archive to blueprint B0001
        logger.archive("B0001").expect("Archive should succeed");

        // 3. Verify files moved
        let archive_dir = forge_dir
            .path()
            .join("archives")
            .join("B0001")
            .join("audit");
        assert!(archive_dir.join("audit.log").exists());
        assert!(archive_dir.join("extra.log").exists());

        // 4. Verify source directory is empty or removed
        let source_dir = forge_dir.path().join(".runtime/audit");
        assert!(!source_dir.exists() || fs::read_dir(source_dir).unwrap().count() == 0);
    }

    #[test]
    fn test_prune_archives_empty_dir_cleanup() {
        let temp = tempdir().unwrap();
        let archive_b1 = temp.path().join("archives/B1/audit");
        std::fs::create_dir_all(&archive_b1).unwrap();

        // Initially exists
        assert!(archive_b1.exists());

        // Prune (nothing to prune but should cleanup empty dir)
        AuditLog::prune_archives(temp.path(), 30).unwrap();

        // Directory should be removed if empty
        assert!(!archive_b1.exists());
    }

    #[test]
    fn test_prune_archives_metadata_fail() {
        let temp = tempdir().unwrap();
        let archives_dir = temp.path().join("archives/B1/audit");
        std::fs::create_dir_all(&archives_dir).unwrap();
        let log_path = archives_dir.join("fail.log");
        std::fs::write(&log_path, "fail").unwrap();

        // On Unix, we can try to make it inaccessible to force metadata fail or mtime fail
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&log_path).unwrap().permissions();
            perms.set_mode(0o000);
            std::fs::set_permissions(&log_path, perms).unwrap();
        }

        // Should skip gracefully
        assert!(AuditLog::prune_archives(temp.path(), 30).is_ok());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&log_path).unwrap().permissions();
            perms.set_mode(0o644);
            std::fs::set_permissions(&log_path, perms).unwrap();
        }
    }

    #[test]
    fn test_prune_archives_missing_dir() {
        let temp = tempdir().unwrap();
        // Should return Ok(()) if archives dir doesn't exist
        assert!(AuditLog::prune_archives(temp.path(), 30).is_ok());
    }

    #[test]
    fn test_prune_archives() {
        let forge_dir = tempdir().unwrap();

        // Create archives/B0001/audit/old.log
        let archive_b1 = forge_dir
            .path()
            .join("archives")
            .join("B0001")
            .join("audit");
        std::fs::create_dir_all(&archive_b1).unwrap();
        let old_log = archive_b1.join("old.log");
        std::fs::write(&old_log, "old content").unwrap();

        // Set mtime to 2020 (old)
        // touch -t YYYYMMDDhhmm
        let status = std::process::Command::new("touch")
            .arg("-t")
            .arg("202001010000")
            .arg(&old_log)
            .status()
            .expect("failed to execute touch");
        assert!(status.success());

        // Create archives/B0002/audit/new.log
        let archive_b2 = forge_dir
            .path()
            .join("archives")
            .join("B0002")
            .join("audit");
        std::fs::create_dir_all(&archive_b2).unwrap();
        let new_log = archive_b2.join("new.log");
        std::fs::write(&new_log, "new content").unwrap();

        // Prune older than 30 days
        AuditLog::prune_archives(forge_dir.path(), 30).unwrap();

        assert!(!old_log.exists(), "Old log should be pruned");
        assert!(new_log.exists(), "New log should remain");
    }

    #[test]
    fn test_prune_archives_disabled() {
        let forge_dir = tempdir().unwrap();

        let archive_b1 = forge_dir
            .path()
            .join("archives")
            .join("B0001")
            .join("audit");
        std::fs::create_dir_all(&archive_b1).unwrap();
        let old_log = archive_b1.join("old.log");
        std::fs::write(&old_log, "old content").unwrap();

        // Set mtime to old
        let status = std::process::Command::new("touch")
            .arg("-t")
            .arg("202001010000")
            .arg(&old_log)
            .status()
            .expect("failed to execute touch");
        assert!(status.success());

        // Prune with 0 days (disabled)
        AuditLog::prune_archives(forge_dir.path(), 0).unwrap();

        assert!(
            old_log.exists(),
            "Old log should NOT be pruned when retention is 0"
        );
    }
}
