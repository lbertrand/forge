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
        Self {
            log_path: forge_dir.as_ref().join("audit").join("audit.log"),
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

        let log_path = forge_dir.path().join("audit").join("audit.log");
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
}
