use crate::pure::ears_parser::validate_ears_syntax;
use crate::registry::read_manifest;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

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
        let manifest = read_manifest(&manifest_path)?;
        let config = match manifest.config.purity {
            Some(c) => c,
            None => return Ok(()),
        };
        for dir_rel in &config.pure_directories {
            let pure_dir = project_root.join(dir_rel);
            if !pure_dir.exists() {
                continue;
            }
            for entry in WalkDir::new(pure_dir) {
                let entry: walkdir::DirEntry = entry?;
                let path = entry.path();
                if path.is_file() {
                    let content = std::fs::read_to_string(&path)?;
                    for pattern in &config.forbidden_patterns {
                        if content.contains(pattern) {
                            anyhow::bail!(
                                "Forbidden pattern '{}' detected in Pure Core module: {}",
                                pattern,
                                path.display()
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

#[derive(serde::Serialize, Debug, PartialEq, Clone, Default)]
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

#[derive(serde::Serialize, Debug, PartialEq, Clone, Default)]
pub struct MutationReport {
    pub total_mutants: u64,
    pub caught: u64,
    pub missed: u64,
    pub percentage: f64,
}

impl MutationValidator {
    pub fn parse_summary(path: &Path) -> Result<MutationReport> {
        let content = std::fs::read_to_string(path)?;
        let json: serde_json::Value = serde_json::from_str(&content)?;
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
    pub fn verify_ears_requirement(text: &str) -> Result<()> {
        let cleaned = text
            .trim_start_matches(|c: char| {
                c == '-' || c == '*' || c == ' ' || c.is_numeric() || c == '.'
            })
            .trim();
        validate_ears_syntax(cleaned).map_err(|e| anyhow!(e))
    }

    pub fn verify_bdd_scenario(text: &str) -> Result<()> {
        let cleaned = text.replace("**", "").replace("*", "").replace("_", "");
        let cleaned_bdd = cleaned
            .trim_start_matches(|c: char| {
                c == '-' || c == '*' || c == ' ' || c.is_numeric() || c == '.'
            })
            .trim();
        if !cleaned_bdd.to_uppercase().starts_with("GIVEN") {
            return Ok(());
        }
        let upper = cleaned_bdd.to_uppercase();
        if !upper.contains("WHEN") || !upper.contains("THEN") {
            anyhow::bail!("BDD scenario must contain WHEN and THEN");
        }
        Ok(())
    }

    pub fn validate_markdown(
        path: &Path,
        is_blueprint: bool,
        project_root: &Path,
    ) -> Result<ValidationReport> {
        let content = std::fs::read_to_string(path)?;
        let rel_path = path.strip_prefix(project_root).unwrap_or(path);
        let mut report = ValidationReport::default();
        let mut current_header = String::new();
        let mut current_sub_header = String::new();

        for (idx, line) in content.lines().enumerate() {
            let line_num = idx + 1;
            let trimmed = line.trim();

            if trimmed.starts_with("## ") {
                current_header = trimmed.to_string();
                current_sub_header = String::new();
                continue;
            }
            if trimmed.starts_with("### ") {
                current_sub_header = trimmed.to_string();
                continue;
            }

            if trimmed.starts_with('*') || trimmed.starts_with('-') {
                let text = trimmed[1..].trim();

                // 1. EARS Validation: Only in Specifications Section 2
                // Blueprints skip EARS validation in Section 2 because it's descriptive Architecture Overview.
                if !is_blueprint
                    && current_header.starts_with("## 2.")
                    && text.to_lowercase().contains("the system shall")
                {
                    if Self::verify_ears_requirement(text).is_err() {
                        report.ears_warnings.push(format!(
                            "Invalid EARS syntax in [{}] at {} (line {})",
                            current_header.trim_start_matches("## ").trim(),
                            rel_path.display(),
                            line_num
                        ));
                    }
                }

                // 2. BDD Validation: Only in the formal Catalog subsection (3.1)
                if current_header.starts_with("## 3.") && current_sub_header.contains("3.1") {
                    if Self::verify_bdd_scenario(text).is_err() {
                        report.bdd_warnings.push(format!(
                            "Incomplete BDD scenario in [{}] at {} (line {})",
                            current_sub_header.trim_start_matches("### ").trim(),
                            rel_path.display(),
                            line_num
                        ));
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

        for req in &task.ears_requirements {
            if let Some(line_num) = find_line_number(&content, req) {
                if req.to_lowercase().contains("the system shall")
                    && Self::verify_ears_requirement(req).is_err()
                {
                    report.ears_warnings.push(format!(
                        "Invalid EARS syntax in [ears_requirements] at {} (line {})",
                        rel_path.display(),
                        line_num
                    ));
                }
            }
        }

        for scenario in &task.bdd_scenarios {
            if let Some(line_num) = find_line_number(&content, scenario) {
                if Self::verify_bdd_scenario(scenario).is_err() {
                    report.bdd_warnings.push(format!(
                        "Incomplete BDD scenario in [bdd_scenarios] at {} (line {})",
                        rel_path.display(),
                        line_num
                    ));
                }
            }
        }
        Ok(report)
    }

    pub fn check_bdd_scenarios(path: &Path, project_root: &Path) -> Result<()> {
        let report = Self::validate_markdown(path, false, project_root)?;
        if !report.bdd_warnings.is_empty() {
            return Err(anyhow!("BDD validation failed for {:?}", path));
        }
        Ok(())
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
    use tempfile::tempdir;

    #[test]
    fn test_specification_validator_validate_markdown() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("spec.md");
        let root = temp.path();

        let content = r#"
## 2. FUNCTIONAL REQUIREMENTS
- Ubiquitous: The system shall do X.
- Descriptive note (ignore this).

## 3. VERIFICATION-FIRST DESIGN
### 3.1 Edge Case Catalog
- **GIVEN** A **WHEN** B **THEN** C
- GIVEN D WHEN E (Incomplete)

### 3.2 Provable Properties
- The system shall maintain state (ignore this because it's in 3.2).
"#;
        std::fs::write(&path, content).unwrap();

        let report = SpecificationValidator::validate_markdown(&path, false, root).unwrap();
        assert_eq!(report.ears_warnings.len(), 0);
        assert_eq!(report.bdd_warnings.len(), 1);
        assert!(report.bdd_warnings[0].contains("(line 9)"));
    }
}
