use crate::registry::read_manifest;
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

    pub fn validate(&self, task_id: &str, test_command: &str) -> Result<()> {
        let log_path = self.forge_dir.join("audit").join("audit.log");
        if !log_path.exists() {
            return Err(anyhow!(
                "TDD compliance check failed: No audit log found at {:?}",
                log_path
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

                if cmd.contains(test_command) {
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
                "TDD compliance check failed: No failing test recorded for command '{}'",
                test_command
            ));
        };

        let Some(pass_ts) = first_pass_after_fail_ts else {
            return Err(anyhow!(
                "TDD compliance check failed: No passing test recorded after failing test"
            ));
        };

        let repo = git2::Repository::open(&self.repo_path)?;
        let mut commit_found = false;
        let mut revwalk = repo.revwalk()?;
        revwalk.push_head()?;

        for oid in revwalk {
            let oid = oid?;
            let commit = repo.find_commit(oid)?;
            let message = commit.message().unwrap_or("");
            if message.contains(task_id) && commit.time().seconds() as u64 >= pass_ts {
                commit_found = true;
                break;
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

pub struct PurityValidator;

impl PurityValidator {
    pub fn check(project_root: &Path) -> Result<()> {
        let manifest_path = project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;
        let config = match manifest.config.purity {
            Some(c) => c,
            None => return Ok(()),
        };
        if config.pure_directories.is_empty() {
            return Ok(());
        }
        for dir_rel in &config.pure_directories {
            let pure_dir = project_root.join(dir_rel);
            if !pure_dir.exists() {
                continue;
            }
            for entry in std::fs::read_dir(pure_dir)? {
                let entry = entry?;
                let path = entry.path();
                let is_target_ext = config.extensions.is_empty()
                    || path
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|ext| config.extensions.contains(&ext.to_string()))
                        .unwrap_or(false);
                if path.is_file() && is_target_ext {
                    let content = std::fs::read_to_string(&path)?;
                    for pattern in &config.forbidden_patterns {
                        if content.contains(pattern) {
                            anyhow::bail!(
                                "Forbidden pattern '{}' detected in Pure Core module: {}",
                                pattern,
                                path.file_name().unwrap_or_default().to_string_lossy()
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct CoverageValidator;

#[derive(serde::Serialize, Debug, PartialEq, Clone)]
pub struct CoverageReport {
    pub total_lines: u64,
    pub covered_lines: u64,
    pub percentage: f64,
}

impl CoverageValidator {
    pub fn parse_lcov(path: &Path) -> Result<CoverageReport> {
        let content = std::fs::read_to_string(path)?;
        let mut total_lines = 0;
        let mut covered_lines = 0;
        for line in content.lines() {
            if let Some(stripped) = line.strip_prefix("LF:") {
                total_lines += stripped.parse::<u64>().unwrap_or(0);
            } else if let Some(stripped) = line.strip_prefix("LH:") {
                covered_lines += stripped.parse::<u64>().unwrap_or(0);
            }
        }
        let percentage = if total_lines > 0 {
            (covered_lines as f64 / total_lines as f64) * 100.0
        } else {
            0.0
        };
        Ok(CoverageReport {
            total_lines,
            covered_lines,
            percentage,
        })
    }
}

pub struct MutationValidator;

#[derive(serde::Serialize, Debug, PartialEq, Clone)]
pub struct MutationReport {
    pub total_mutants: u64,
    pub caught: u64,
    pub missed: u64,
    pub percentage: f64,
}

impl MutationValidator {
    /// Parses a JSON mutation report (compatible with cargo-mutants summary format).
    pub fn parse_summary(path: &Path) -> Result<MutationReport> {
        let content = std::fs::read_to_string(path)?;
        let json: serde_json::Value = serde_json::from_str(&content)?;

        // cargo-mutants --json-summary format
        let total = json["total_mutants"].as_u64().unwrap_or(0);
        let caught = json["caught"].as_u64().unwrap_or(0);
        let missed = json["missed"].as_u64().unwrap_or(0);

        let percentage = if total > 0 {
            (caught as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        Ok(MutationReport {
            total_mutants: total,
            caught,
            missed,
            percentage,
        })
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
        let result = validator.validate("B0001-T18", "cargo test");
        assert!(result.is_err());
    }

    #[test]
    fn test_validator_succeeds_with_valid_tdd_sequence() {
        let repo_dir = tempdir().unwrap();
        let forge_dir = tempdir().unwrap();
        let audit_log = AuditLog::new(forge_dir.path());
        let task_id = "B0001-T18";
        let params = serde_json::json!({"command": "cargo test"});
        let failure_res =
            serde_json::json!({"exit_code": 1, "stdout": "", "stderr": "test failed"});
        audit_log
            .record("run_shell_command", &params, &failure_res, 100)
            .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let success_res =
            serde_json::json!({"exit_code": 0, "stdout": "test passed", "stderr": ""});
        audit_log
            .record("run_shell_command", &params, &success_res, 100)
            .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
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
        let result = validator.validate(task_id, "cargo test");
        assert!(result.is_ok());
    }

    #[test]
    fn test_mutation_validator_parse_summary() {
        let temp = tempdir().unwrap();
        let report_path = temp.path().join("mutants.json");
        let report_json = serde_json::json!({
            "total_mutants": 10,
            "caught": 8,
            "missed": 2
        });
        std::fs::write(&report_path, report_json.to_string()).unwrap();

        let report = MutationValidator::parse_summary(&report_path).unwrap();
        assert_eq!(report.total_mutants, 10);
        assert_eq!(report.caught, 8);
        assert_eq!(report.missed, 2);
        assert_eq!(report.percentage, 80.0);
    }

    #[test]
    fn test_purity_validator_no_config() {
        let temp = tempdir().unwrap();
        let manifest_path = temp.path().join("forge/registry/manifest.json");
        std::fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        std::fs::write(&manifest_path, r#"{"project":"Test","version":"0.1.0","specifications":[],"config":{}}"#).unwrap();
        
        assert!(PurityValidator::check(temp.path()).is_ok());
    }

    #[test]
    fn test_coverage_validator_parse_lcov_empty() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("empty.info");
        std::fs::write(&path, "TN:\nSF:file.rs\nend_of_record\n").unwrap();
        
        let report = CoverageValidator::parse_lcov(&path).unwrap();
        assert_eq!(report.total_lines, 0);
        assert_eq!(report.percentage, 0.0);
    }
}
