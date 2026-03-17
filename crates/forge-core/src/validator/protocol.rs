use crate::registry::read_manifest;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub struct ProtocolValidator {
    _repo_path: PathBuf,
    forge_dir: PathBuf,
}

impl ProtocolValidator {
    pub fn new(repo_path: &Path, forge_dir: &Path) -> Self {
        Self {
            _repo_path: repo_path.to_path_buf(),
            forge_dir: forge_dir.to_path_buf(),
        }
    }

    pub fn validate(&self, task_id: &str, test_command: &str) -> Result<()> {
        let log_path = self.forge_dir.join(".runtime/audit/audit.log");
        if !log_path.exists() {
            return Err(anyhow!("Audit log not found. Cannot verify protocol."));
        }

        let content = std::fs::read_to_string(&log_path)?;
        let mut test_failed = false;
        let mut test_passed = false;

        for line in content.lines() {
            if let Ok(entry) = serde_json::from_str::<crate::audit::AuditEntry>(line)
                && entry.tool == "run_shell_command"
                && entry
                    .task_id
                    .as_deref()
                    .is_some_and(|tid| tid.ends_with(task_id))
                && entry.parameters["command"]
                    .as_str()
                    .is_some_and(|c| c.contains(test_command))
            {
                if entry.result["exit_code"].as_i64() != Some(0) {
                    test_failed = true;
                } else if test_failed {
                    test_passed = true;
                }
            }
        }

        if !test_failed {
            return Err(anyhow!(
                "RE-1 (RED Phase) Violated: No failing test recorded for task {}",
                task_id
            ));
        }
        if !test_passed {
            return Err(anyhow!(
                "RE-2 (GREEN Phase) Violated: No passing test recorded after failure for task {}",
                task_id
            ));
        }

        // Verify coverage gate
        let manifest_path = self.forge_dir.join("registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;
        if let Some(coverage_gate) = manifest.config.gates.get("coverage") {
            let lcov_path = self.forge_dir.join("../target/lcov.info");
            if lcov_path.exists() {
                let report = crate::validator::metrics::CoverageValidator::parse_lcov(&lcov_path)?;
                if let Some(threshold) = coverage_gate.threshold {
                    if report.percentage < threshold {
                        return Err(anyhow!(
                            "Coverage threshold not met: {:.2}% < {:.2}%",
                            report.percentage,
                            threshold
                        ));
                    }
                }
            }
        }

        Ok(())
    }
}
