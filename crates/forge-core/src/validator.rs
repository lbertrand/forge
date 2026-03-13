use crate::registry::read_manifest;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use crate::pure::ears_parser::validate_ears_syntax;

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
        let log_path = self.forge_dir.join(".runtime/audit").join("audit.log");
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
        if !manifest_path.exists() {
            return Ok(());
        }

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
            for entry in WalkDir::new(pure_dir) {
                let entry: walkdir::DirEntry = entry?;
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
            let line = line.trim();
            if let Some(stripped) = line.strip_prefix("LF:") {
                total_lines += stripped.trim().parse::<u64>().unwrap_or(0);
            } else if let Some(stripped) = line.strip_prefix("LH:") {
                covered_lines += stripped.trim().parse::<u64>().unwrap_or(0);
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

        // cargo-mutants --json-summary format uses "total" or "total_mutants"
        let total = json["total_mutants"]
            .as_u64()
            .or_else(|| json["total"].as_u64())
            .unwrap_or(0);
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

#[derive(Default, Debug)]
pub struct ValidationReport {
    pub ears_warnings: Vec<String>,
    pub bdd_warnings: Vec<String>,
}

impl ValidationReport {
    pub fn is_empty(&self) -> bool {
        self.ears_warnings.is_empty() && self.bdd_warnings.is_empty()
    }

    pub fn append(&mut self, mut other: ValidationReport) {
        self.ears_warnings.append(&mut other.ears_warnings);
        self.bdd_warnings.append(&mut other.bdd_warnings);
    }
}

pub struct SpecificationValidator;

impl SpecificationValidator {
    /// Checks if a Markdown file contains BDD scenarios (GIVEN / WHEN / THEN).
    pub fn check_bdd_scenarios(path: &Path, project_root: &Path) -> Result<()> {
        let report = Self::validate_markdown(path, false, project_root)?;
        if !report.bdd_warnings.is_empty() {
            return Err(anyhow!("BDD validation failed for {:?}", path));
        }
        Ok(())
    }

    pub fn validate_markdown(
        path: &Path,
        _is_blueprint: bool,
        project_root: &Path,
    ) -> Result<ValidationReport> {
        let content = std::fs::read_to_string(path)?;
        let rel_path = path.strip_prefix(project_root).unwrap_or(path);
        let mut report = ValidationReport::default();
        let mut current_header = String::new();

        for (idx, line) in content.lines().enumerate() {
            let line_num = idx + 1;
            let trimmed = line.trim();

            if trimmed.starts_with("## ") {
                current_header = trimmed.to_string();
                continue;
            }

            // Only check lines that look like list items
            if trimmed.starts_with('*') || trimmed.starts_with('-') {
                let text = trimmed[1..].trim();
                
                // 1. EARS Validation: Only in sections explicitly marked for EARS (usually Specs Section 2)
                if current_header.to_uppercase().contains("FUNCTIONAL REQUIREMENTS") {
                    if text.to_lowercase().contains("the system shall") {
                        let cleaned_ears = text.trim_start_matches(|c: char| c == '-' || c == '*' || c == ' ' || c.is_numeric() || c == '.').trim();
                        if validate_ears_syntax(cleaned_ears).is_err() {
                            report.ears_warnings.push(format!(
                                "Invalid EARS syntax in [{}] at {} (line {})",
                                current_header.trim_start_matches("## ").trim(),
                                rel_path.display(),
                                line_num
                            ));
                        }
                    }
                } 
                
                // 2. BDD Validation: In sections explicitly marked for BDD
                if current_header.to_uppercase().contains("BDD SCENARIOS") || current_header.to_uppercase().contains("VERIFICATION-FIRST DESIGN") {
                    let cleaned = text.replace("**", "").replace("*", "").replace("_", "");
                    if cleaned.to_uppercase().starts_with("GIVEN") {
                        let has_when = cleaned.to_uppercase().contains("WHEN");
                        let has_then = cleaned.to_uppercase().contains("THEN");
                        if !has_when || !has_then {
                            report.bdd_warnings.push(format!(
                                "Incomplete BDD scenario in [{}] at {} (line {})",
                                current_header.trim_start_matches("## ").trim(),
                                rel_path.display(),
                                line_num
                            ));
                        }
                    }
                }
            }
        }

        Ok(report)
    }

    pub fn validate_task(
        task: &crate::registry::Task,
        path: &Path,
        project_root: &Path,
    ) -> Result<ValidationReport> {
        let content = std::fs::read_to_string(path)?;
        let rel_path = path.strip_prefix(project_root).unwrap_or(path);
        let mut report = ValidationReport::default();

        // 1. Task EARS Requirements
        for req in &task.ears_requirements {
            if let Some(line_num) = find_line_number(&content, req) {
                if validate_ears_syntax(req).is_err() {
                    report.ears_warnings.push(format!(
                        "Invalid EARS syntax in [ears_requirements] at {} (line {})",
                        rel_path.display(),
                        line_num
                    ));
                }
            }
        }

        // 2. Task BDD Scenarios
        for scenario in &task.bdd_scenarios {
            if let Some(line_num) = find_line_number(&content, scenario) {
                let cleaned = scenario.replace("**", "").replace("*", "").replace("_", "");
                if cleaned.to_uppercase().starts_with("GIVEN") {
                    let has_when = cleaned.to_uppercase().contains("WHEN");
                    let has_then = cleaned.to_uppercase().contains("THEN");
                    if !has_when || !has_then {
                        report.bdd_warnings.push(format!(
                            "Incomplete BDD scenario in [bdd_scenarios] at {} (line {})",
                            rel_path.display(),
                            line_num
                        ));
                    }
                }
            }
        }

        Ok(report)
    }
}

fn find_line_number(content: &str, target: &str) -> Option<usize> {
    for (idx, line) in content.lines().enumerate() {
        if line.contains(target) {
            return Some(idx + 1);
        }
    }
    None
}

pub struct ModularityValidator;

impl ModularityValidator {
    pub fn check_file_health(path: &Path) -> Result<()> {
        if !path.exists() {
            return Err(anyhow!("File not found: {:?}", path));
        }

        let content = std::fs::read_to_string(path)?;
        let line_count = content.lines().count();

        // SCALPEL Standards: Thresholds are stack-specific (Rust: 300-500)
        // We use a pragmatic threshold of 500 lines for the aggregate "Effectful Shell"
        // and suggest 300 for "Pure Core".
        let limit = 500;

        if line_count > limit {
            anyhow::bail!(
                "SCALPEL modularity violation: File {:?} has {} lines (Limit: {}). Decomposition required (RE-33).",
                path,
                line_count,
                limit
            );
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
        let result = validator.validate("B0001-T18", "cargo test");
        assert!(result.is_err());
    }

    #[test]
    fn test_specification_validator_bdd_check() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("spec.md");
        let root = temp.path();

        // 1. Missing GIVEN
        std::fs::write(&path, "## 3. VERIFICATION-FIRST DESIGN\n- WHEN something happens THEN something results").unwrap();
        assert!(SpecificationValidator::check_bdd_scenarios(&path, root).is_err());

        // 2. All present
        std::fs::write(
            &path,
            "## 3. VERIFICATION-FIRST DESIGN\n- GIVEN a state WHEN something happens THEN something results",
        )
        .unwrap();
        assert!(SpecificationValidator::check_bdd_scenarios(&path, root).is_ok());
    }

    #[test]
    fn test_specification_validator_validate_markdown() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("spec.md");
        let root = temp.path();

        let content = r#"
# 1. Introduction
Some intro.

## 2. FUNCTIONAL REQUIREMENTS
- Ubiquitous: The system shall do X.
- The system shall do Y. (Invalid EARS)
- Event-driven: When Z, the system shall do W.

## 3. VERIFICATION-FIRST DESIGN
- **GIVEN** A **WHEN** B **THEN** C
- GIVEN D WHEN E (Incomplete)
"#;
        std::fs::write(&path, content).unwrap();

        let report = SpecificationValidator::validate_markdown(&path, false, root).unwrap();
        assert_eq!(report.ears_warnings.len(), 1);
        assert!(report.ears_warnings[0].contains("Invalid EARS syntax in [2. FUNCTIONAL REQUIREMENTS]"));
        assert!(report.ears_warnings[0].contains("(line 7)"));
        assert_eq!(report.bdd_warnings.len(), 1);
        assert!(report.bdd_warnings[0].contains("Incomplete BDD scenario in [3. VERIFICATION-FIRST DESIGN]"));
        assert!(report.bdd_warnings[0].contains("(line 12)"));
    }

    #[test]
    fn test_modularity_validator_basic() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("core.rs");

        // 1. Small file
        std::fs::write(&file_path, "fn main() {}").unwrap();
        assert!(ModularityValidator::check_file_health(&file_path).is_ok());

        // 2. Large file (simulated)
        let content = "line\n".repeat(501);
        std::fs::write(&file_path, content).unwrap();
        let result = ModularityValidator::check_file_health(&file_path);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("SCALPEL modularity violation")
        );
    }
}
