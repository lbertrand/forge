use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub struct ProtocolValidator {
    repo_path: PathBuf,
    forge_dir: PathBuf,
}

impl ProtocolValidator {
    pub fn new<P: AsRef<Path>>(repo_path: P, forge_dir: P) -> Self {
        Self {
            repo_path: repo_path.as_ref().to_path_buf(),
            forge_dir: forge_dir.as_ref().to_path_buf(),
        }
    }

    pub fn validate(&self, task_id: &str) -> Result<()> {
        let log_path = self.forge_dir.join("audit").join("audit.log");
        if !log_path.exists() {
            return Err(anyhow!(
                "TDD compliance check failed: No failing test recorded in audit log"
            ));
        }

        let content = std::fs::read_to_string(log_path)?;
        let mut first_fail_ts = None;
        let mut first_pass_after_fail_ts = None;

        for line in content.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let entry: crate::audit::AuditEntry = serde_json::from_str(line)?;

            if entry.tool == "run_shell_command" {
                let cmd = entry
                    .parameters
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if cmd.contains("test") {
                    let exit_code = entry
                        .result
                        .get("exit_code")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    if exit_code > 0 && first_fail_ts.is_none() {
                        first_fail_ts = Some(entry.timestamp_secs);
                    } else if first_fail_ts.is_some()
                        && exit_code == 0
                        && first_pass_after_fail_ts.is_none()
                    {
                        first_pass_after_fail_ts = Some(entry.timestamp_secs);
                    }
                }
            }
        }

        let Some(_) = first_fail_ts else {
            return Err(anyhow!(
                "TDD compliance check failed: No failing test recorded in audit log"
            ));
        };

        let Some(pass_ts) = first_pass_after_fail_ts else {
            return Err(anyhow!(
                "TDD compliance check failed: No passing test recorded after failing test"
            ));
        };

        // Git history analysis
        let repo = git2::Repository::open(&self.repo_path)?;
        let mut commit_found = false;

        if let Ok(mut revwalk) = repo.revwalk()
            && revwalk.push_head().is_ok()
        {
            for oid in revwalk {
                let oid = oid?;
                let commit = repo.find_commit(oid)?;
                let message = commit.message().unwrap_or("");
                if message.contains(task_id) {
                    // Check if commit happened after the passing test
                    // git2 commit time is in seconds
                    if commit.time().seconds() as u64 >= pass_ts {
                        commit_found = true;
                        break;
                    }
                }
            }
        }

        if !commit_found {
            return Err(anyhow!(
                "TDD compliance check failed: No commit found after passing test for task {}",
                task_id
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditLog;
    use tempfile::tempdir;

    #[test]
    fn test_validator_fails_when_no_audit_log() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());

        let result = validator.validate("B0001-T18");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "TDD compliance check failed: No failing test recorded in audit log"
        );
    }

    #[test]
    fn test_validator_succeeds_with_valid_tdd_sequence() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());
        let task_id = "B0001-T18";

        // 1. Record a failing test run
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();

        std::thread::sleep(std::time::Duration::from_secs(1));
        // 2. Record a passing test run
        let success_res =
            serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        std::thread::sleep(std::time::Duration::from_secs(1));
        // 3. Commit with the task ID
        let repo = git2::Repository::init(repo_dir.path()).unwrap();
        let mut index = repo.index().unwrap();
        let id = index.write_tree().unwrap();
        let tree = repo.find_tree(id).unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            &format!("feat({}): valid commit", task_id),
            &tree,
            &[],
        )
        .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        assert!(
            result.is_ok(),
            "Validator should succeed when failing then passing tests are recorded and a commit follows. Error: {:?}",
            result.err()
        );
    }

    #[test]
    fn test_validator_fails_without_commits() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());
        let task_id = "B0001-T18";

        // Initialize git repo without any commits
        let _repo = git2::Repository::init(repo_dir.path()).unwrap();

        // 1. Record failing test
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();

        std::thread::sleep(std::time::Duration::from_secs(1));
        // 2. Record passing test
        let success_res =
            serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        // This should fail because we don't have a commit with the task ID
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("No commit found after passing test for task")
        );
    }

    #[test]
    fn test_validator_fails_if_commit_before_tests() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());
        let task_id = "B0001-T18";

        // 1. Commit first
        let repo = git2::Repository::init(repo_dir.path()).unwrap();
        let mut index = repo.index().unwrap();
        let id = index.write_tree().unwrap();
        let tree = repo.find_tree(id).unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            &format!("feat({}): premature commit", task_id),
            &tree,
            &[],
        )
        .unwrap();

        std::thread::sleep(std::time::Duration::from_secs(1));
        // 2. Record a failing test run
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();

        std::thread::sleep(std::time::Duration::from_secs(1));
        // 3. Record a passing test run
        let success_res =
            serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        assert!(
            result.is_err(),
            "Validator should fail if commit is before tests"
        );
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("No commit found after passing test")
        );
    }
}

#[cfg(test)]
mod additional_validator_tests {
    use super::*;
    use crate::audit::AuditLog;
    use tempfile::tempdir;

    #[test]
    fn test_validator_fails_if_no_passing_test() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());
        let task_id = "B0001-T18";

        // 1. Record failing test
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("No passing test recorded after failing test")
        );
    }
}

#[cfg(test)]
mod final_coverage_tests {
    use super::*;
    use crate::audit::AuditLog;
    use tempfile::tempdir;

    #[test]
    fn test_validator_fails_if_no_failing_test_in_log() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());

        // Record only success (skipped failure)
        let params = serde_json::json!({"command": "cargo test"});
        let success_res =
            serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate("B0001-T01");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("No failing test recorded")
        );
    }
}

#[cfg(test)]
mod final_validator_gaps {
    use super::*;
    use crate::audit::AuditLog;
    use tempfile::tempdir;

    #[test]
    fn test_validator_fails_if_only_passing_test_in_log() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());

        // Record only success (skipped failure)
        let params = serde_json::json!({"command": "cargo test"});
        let success_res =
            serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate("B0001-T01");
        // This covers line 61
        assert!(result.is_err());
    }

    #[test]
    fn test_validator_with_empty_line_in_audit_log() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_dir = forge_dir.path().join("audit");
        std::fs::create_dir_all(&audit_dir).unwrap();
        let log_path = audit_dir.join("audit.log");

        // Valid entry followed by an empty line
        let entry = serde_json::json!({
            "timestamp_secs": 123456,
            "tool": "run_shell_command",
            "parameters": {"command": "cargo test"},
            "result": {"exit_code": 1},
            "duration_ms": 10
        });
        let content = format!("{}\n\n", entry);
        std::fs::write(&log_path, content).unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate("B0001-T01");
        // This should skip the empty line and then fail because of missing passing test
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("No passing test recorded after failing test")
        );
    }
}
