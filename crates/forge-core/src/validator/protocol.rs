use crate::registry::read_manifest;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub struct ProtocolValidator {
    repo_path: PathBuf,
    forge_dir: PathBuf,
}

impl ProtocolValidator {
    pub fn new(repo_path: &Path, forge_dir: &Path) -> Self {
        Self {
            repo_path: repo_path.to_path_buf(),
            forge_dir: forge_dir.to_path_buf(),
        }
    }

    pub fn validate(
        &self,
        _task_id: &str,
        _test_command: &str,
        global_id: Option<&str>,
    ) -> Result<()> {
        let manifest_path = self.forge_dir.join("registry/manifest.json");
        let manifest = read_manifest(&manifest_path, global_id)?;

        // 1. Coverage Gate Threshold Check
        if let Some(coverage_gate) = manifest.config.gates.get("coverage") {
            let lcov_path = self.repo_path.join("target/lcov.info");
            if lcov_path.exists() {
                let report = crate::validator::metrics::CoverageValidator::parse_lcov(&lcov_path)?;
                if let Some(threshold) = coverage_gate.threshold
                    && report.percentage < threshold
                {
                    return Err(anyhow!(
                        "Coverage threshold not met: {:.2}% < {:.2}%",
                        report.percentage,
                        threshold
                    ));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{GateDefinition, Manifest};
    use std::fs;
    use tempfile::tempdir;

    mod when_validating_protocol {
        use super::*;

        #[test]
        fn should_fail_when_coverage_threshold_not_met() {
            let temp = tempdir().unwrap();
            let path = temp.path();
            let forge_dir = path.join("forge");
            let reg_dir = forge_dir.join("registry");
            fs::create_dir_all(&reg_dir).unwrap();

            let mut manifest = Manifest::default();
            manifest.config.gates.insert(
                "coverage".to_string(),
                GateDefinition {
                    command: "llvm-cov".to_string(),
                    threshold: Some(95.0),
                    ..Default::default()
                },
            );
            crate::registry::write_manifest(&reg_dir.join("manifest.json"), &manifest).unwrap();

            // Create mock LCOV with low coverage (50%)
            let target_dir = path.join("target");
            fs::create_dir_all(&target_dir).unwrap();
            fs::write(
                target_dir.join("lcov.info"),
                "SF:test.rs\nDA:1,1\nSF:test2.rs\nDA:1,0\nend_of_record",
            )
            .unwrap();

            let validator = ProtocolValidator::new(path, &forge_dir);
            let res = validator.validate("T1", "llvm-cov", None);
            assert!(res.is_err());
            assert!(
                res.unwrap_err()
                    .to_string()
                    .contains("Coverage threshold not met")
            );
        }
    }
}
