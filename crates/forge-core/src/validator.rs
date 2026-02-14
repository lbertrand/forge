use crate::audit::AuditLog;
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
        let mut failing_test_found = false;
        let mut passing_test_found = false;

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
                    if exit_code > 0 {
                        failing_test_found = true;
                    } else if failing_test_found && exit_code == 0 {
                        passing_test_found = true;
                    }
                }
            }
        }

        if !failing_test_found {
            return Err(anyhow!(
                "TDD compliance check failed: No failing test recorded in audit log"
            ));
        }
        if !passing_test_found {
            return Err(anyhow!(
                "TDD compliance check failed: No passing test recorded after failing test"
            ));
        }

        // Git history analysis
        let repo = git2::Repository::open(&self.repo_path)?;
        let mut commit_found = false;

        if let Ok(mut revwalk) = repo.revwalk() {
            if revwalk.push_head().is_ok() {
                for oid in revwalk {
                    let oid = oid?;
                    let commit = repo.find_commit(oid)?;
                    if let Some(msg) = commit.message() {
                        if msg.contains(task_id) {
                            commit_found = true;
                            break;
                        }
                    }
                }
            }
        }

        if !commit_found {
            return Err(anyhow!(
                "TDD compliance check failed: No commits found for task {}",
                task_id
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

        // Initialize git repo and add a commit with the task ID to satisfy the new requirement
        let repo = git2::Repository::init(repo_dir.path()).unwrap();
        let mut index = repo.index().unwrap();
        let id = index.write_tree().unwrap();
        let tree = repo.find_tree(id).unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            &format!("feat({}): initial commit", task_id),
            &tree,
            &[],
        )
        .unwrap();

        // 1. Record a failing test run
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();

        // 2. Record a passing test run
        let success_res = serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        assert!(
            result.is_ok(),
            "Validator should succeed when failing then passing tests are recorded and a commit exists. Error: {:?}",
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

        // 2. Record passing test
        let success_res = serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        // This should fail because we don't have a commit with the task ID
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("No commits found for task"));
    }

    #[test]
    fn test_validator_fails_without_passing_test() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());
        let task_id = "B0001-T18";

        // Initialize git repo and add a commit
        let repo = git2::Repository::init(repo_dir.path()).unwrap();
        let mut index = repo.index().unwrap();
        let id = index.write_tree().unwrap();
        let tree = repo.find_tree(id).unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            &format!("feat({}): initial commit", task_id),
            &tree,
            &[],
        )
        .unwrap();

        // 1. Record only a failing test run
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();

        let validator = ProtocolValidator::new(repo_dir.path(), forge_dir.path());
        let result = validator.validate(task_id);

        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("No passing test recorded after failing test"));
    }
}
