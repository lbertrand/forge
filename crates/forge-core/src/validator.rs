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
        if !manifest_path.exists() {
            return Ok(());
        }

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
                    let content = std::fs::read_to_string(path)?;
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
        _is_blueprint: bool,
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

                if current_header.starts_with("## 2.")
                    && (text.to_lowercase().contains("the system shall")
                        || text.to_lowercase().contains("shall"))
                    && Self::verify_ears_requirement(text).is_err()
                {
                    report.ears_warnings.push(format!(
                        "Invalid EARS syntax in [{}] at {} (line {}): {}",
                        current_header.trim_start_matches("## ").trim(),
                        rel_path.display(),
                        line_num,
                        text
                    ));
                }

                if current_header.starts_with("## 3.")
                    && current_sub_header.contains("3.1")
                    && Self::verify_bdd_scenario(text).is_err()
                {
                    report.bdd_warnings.push(format!(
                        "Incomplete BDD scenario in [{}] at {} (line {})",
                        current_sub_header.trim_start_matches("### ").trim(),
                        rel_path.display(),
                        line_num
                    ));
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

        // 1. Task EARS Requirements (Section: ears_requirements)
        for req in &task.ears_requirements {
            match find_line_number(&content, req) {
                Some(line_num)
                    if req.to_lowercase().contains("the system shall")
                        && Self::verify_ears_requirement(req).is_err() =>
                {
                    report.ears_warnings.push(format!(
                        "Invalid EARS syntax in [ears_requirements] at {} (line {})",
                        rel_path.display(),
                        line_num
                    ));
                }
                _ => {}
            }
        }

        // 2. Task BDD Scenarios (Section: bdd_scenarios)
        for scenario in &task.bdd_scenarios {
            match find_line_number(&content, scenario) {
                Some(line_num) if Self::verify_bdd_scenario(scenario).is_err() => {
                    report.bdd_warnings.push(format!(
                        "Incomplete BDD scenario in [bdd_scenarios] at {} (line {})",
                        rel_path.display(),
                        line_num
                    ));
                }
                _ => {}
            }
        }
        Ok(report)
    }

    pub fn check_bdd_scenarios(path: &Path, project_root: &Path) -> Result<()> {
        let report = Self::validate_markdown(path, false, project_root)?;
        if !report.bdd_warnings.is_empty() {
            anyhow::bail!(
                "BDD validation failed for {:?}: {}",
                path,
                report.bdd_warnings.join(", ")
            );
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

#[derive(serde::Serialize, Debug, PartialEq, Clone, Default)]
pub struct ModularityReport {
    pub line_count: usize,
    pub structs: usize,
    pub enums: usize,
    pub functions: usize,
    pub impls: usize,
}

pub struct ModularityValidator;

impl ModularityValidator {
    pub fn check_file_health(path: &Path) -> Result<ModularityReport> {
        if !path.exists() {
            return Err(anyhow!("File not found: {:?}", path));
        }
        let content = std::fs::read_to_string(path)?;
        let line_count = content.lines().count();

        let mut structs = 0;
        let mut enums = 0;
        let mut functions = 0;
        let mut impls = 0;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            // We need to handle multiple definitions on a single line for the test case
            // "struct A; enum B { C } fn d() {} impl A {}"
            // We split by ';' or '}' to catch them.
            let parts = line.split([';', '}']);
            for part in parts {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }

                if part.starts_with("struct ") || part.contains(" struct ") {
                    structs += 1;
                }
                if part.starts_with("enum ") || part.contains(" enum ") {
                    enums += 1;
                }
                if part.starts_with("fn ") || part.contains(" fn ") || part.contains("async fn ") {
                    functions += 1;
                }
                if part.starts_with("impl ") || part.contains(" impl ") {
                    impls += 1;
                }
            }
        }

        let limit = 500;
        if line_count > limit {
            anyhow::bail!(
                "SCALPEL modularity violation: File {:?} has {} lines (Limit: {}). Decomposition required (RE-33).",
                path,
                line_count,
                limit
            );
        }

        Ok(ModularityReport {
            line_count,
            structs,
            enums,
            functions,
            impls,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditEntry;
    use crate::registry::Manifest;
    use tempfile::tempdir;

    #[test]
    fn test_specification_validator_validate_markdown() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("spec.md");
        let root = temp.path();

        let content = r#"
## 2. FUNCTIONAL REQUIREMENTS
- Ubiquitous: The system shall do X.
- The system shall invalid requirement.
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
        assert_eq!(report.ears_warnings.len(), 1);
        assert!(report.ears_warnings[0].contains("line 4"));
        assert_eq!(report.bdd_warnings.len(), 1);
        assert!(report.bdd_warnings[0].contains("(line 10)"));
    }

    #[test]
    fn test_verify_ears_requirement() {
        assert!(
            SpecificationValidator::verify_ears_requirement("Ubiquitous: The system shall work.")
                .is_ok()
        );
        assert!(SpecificationValidator::verify_ears_requirement("Invalid syntax").is_err());
    }

    #[test]
    fn test_verify_bdd_scenario() {
        assert!(SpecificationValidator::verify_bdd_scenario("GIVEN a WHEN b THEN c").is_ok());
        assert!(SpecificationValidator::verify_bdd_scenario("GIVEN a THEN c").is_err());
        assert!(SpecificationValidator::verify_bdd_scenario("Not a BDD").is_ok()); // Should return Ok if not starting with GIVEN
    }

    #[test]
    fn test_check_bdd_scenarios() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("spec.md");
        let root = temp.path();

        // 1. Success
        std::fs::write(
            &path,
            "## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n- GIVEN a WHEN b THEN c",
        )
        .unwrap();
        assert!(SpecificationValidator::check_bdd_scenarios(&path, root).is_ok());

        // 2. Failure (Missing WHEN)
        std::fs::write(
            &path,
            "## 3. VERIFICATION-FIRST DESIGN\n### 3.1 Edge Case Catalog\n- GIVEN a THEN c",
        )
        .unwrap();
        assert!(SpecificationValidator::check_bdd_scenarios(&path, root).is_err());
    }

    #[test]
    fn test_find_line_number() {
        let content = "line1\nline2\nline3";
        assert_eq!(find_line_number(content, "line2"), Some(2));
        assert_eq!(find_line_number(content, "missing"), None);
    }

    #[test]
    fn test_modularity_validator() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("test.rs");

        // 1. Missing file
        assert!(ModularityValidator::check_file_health(&path).is_err());

        // 2. Valid file
        std::fs::write(&path, "struct A; enum B { C } fn d() {} impl A {}").unwrap();
        let report = ModularityValidator::check_file_health(&path).unwrap();
        assert_eq!(report.line_count, 1);
        assert_eq!(report.structs, 1);
        assert_eq!(report.enums, 1);
        assert_eq!(report.functions, 1);
        assert_eq!(report.impls, 1);

        // 3. Line limit violation
        let content = "fn test() {}\n".repeat(501);
        std::fs::write(&path, content).unwrap();
        assert!(ModularityValidator::check_file_health(&path).is_err());
    }

    #[test]
    fn test_coverage_validator() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("coverage.lcov");

        // 1. Missing file
        assert!(CoverageValidator::parse_lcov(&temp.path().join("missing")).is_err());

        // 2. Valid
        let content = "TN:\nSF:src/lib.rs\nLF:10\nLH:8\nend_of_record\n";
        std::fs::write(&path, content).unwrap();
        let report = CoverageValidator::parse_lcov(&path).unwrap();
        assert_eq!(report.percentage, 80.0);

        // 3. Malformed LCOV (missing LF/LH)
        std::fs::write(&path, "TN:\nSF:src/lib.rs\nend_of_record\n").unwrap();
        let report = CoverageValidator::parse_lcov(&path).unwrap();
        assert_eq!(report.total_lines, 0);
    }

    #[test]
    fn test_specification_validator_ears_errors() {
        // Test various EARS syntax errors
        assert!(
            SpecificationValidator::verify_ears_requirement("When X happens, the system shall Y")
                .is_err()
        ); // Missing keyword prefix
        assert!(
            SpecificationValidator::verify_ears_requirement("Ubiquitous: system shall").is_err()
        ); // Missing "The" or "shall"
        assert!(
            SpecificationValidator::verify_ears_requirement("Event-driven: If X, system should Y")
                .is_err()
        ); // Wrong terminology
    }

    #[test]
    fn test_mutation_validator() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("mutation.json");

        // 1. Valid
        let content = r#"{"total_mutants": 100, "caught": 9, "missed": 1}"#;
        std::fs::write(&path, content).unwrap();
        let report = MutationValidator::parse_summary(&path).unwrap();
        assert_eq!(report.percentage, 9.0);

        // 2. Missing file
        assert!(MutationValidator::parse_summary(&temp.path().join("missing.json")).is_err());

        // 3. Malformed JSON
        std::fs::write(&path, "{ invalid").unwrap();
        assert!(MutationValidator::parse_summary(&path).is_err());
    }

    #[test]
    fn test_purity_validator() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let forge_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&forge_dir).unwrap();

        let mut manifest = Manifest::default();
        manifest.config.purity = Some(crate::registry::PurityConfig {
            pure_directories: vec!["src/pure".to_string()],
            forbidden_patterns: vec!["std::fs".to_string()],
            extensions: vec![".rs".to_string()],
        });
        std::fs::write(
            project_root.join("forge/registry/manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let pure_dir = project_root.join("src/pure");
        std::fs::create_dir_all(&pure_dir).unwrap();

        // 1. Valid pure file
        std::fs::write(
            pure_dir.join("lib.rs"),
            "fn add(a: i32, b: i32) -> i32 { a + b }",
        )
        .unwrap();
        assert!(PurityValidator::check(project_root).is_ok());

        // 2. Invalid pure file
        std::fs::write(pure_dir.join("impure.rs"), "use std::fs;").unwrap();
        assert!(PurityValidator::check(project_root).is_err());
    }

    #[test]
    fn test_purity_validator_missing_dir() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let forge_dir = project_root.join("forge/registry");
        std::fs::create_dir_all(&forge_dir).unwrap();

        let mut manifest = Manifest::default();
        manifest.config.purity = Some(crate::registry::PurityConfig {
            pure_directories: vec!["src/missing".to_string()],
            forbidden_patterns: vec!["std::fs".to_string()],
            extensions: vec![".rs".to_string()],
        });
        std::fs::write(
            project_root.join("forge/registry/manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        assert!(PurityValidator::check(project_root).is_ok());
    }

    #[test]
    fn test_validate_task() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();

        let blueprint_dir = project_root.join("forge/registry/blueprints/B1/tasks");
        std::fs::create_dir_all(&blueprint_dir).unwrap();
        let task_path = blueprint_dir.join("T1.json");

        let task = crate::registry::Task {
            id: "T1".to_string(),
            ears_requirements: vec![
                "Ubiquitous: The system shall work.".to_string(),
                "The system shall invalid requirement.".to_string(),
            ],
            bdd_scenarios: vec![
                "GIVEN a WHEN b THEN c".to_string(),
                "GIVEN invalid".to_string(),
            ],
            ..Default::default()
        };
        std::fs::write(&task_path, serde_json::to_string(&task).unwrap()).unwrap();

        let report =
            SpecificationValidator::validate_task(&task, &task_path, project_root).unwrap();
        assert_eq!(report.ears_warnings.len(), 1);
        assert_eq!(report.bdd_warnings.len(), 1);
    }

    #[test]
    fn test_protocol_validator() {
        let temp = tempdir().unwrap();
        let project_root = temp.path();
        let forge_dir = project_root.join("forge");
        let audit_dir = forge_dir.join(".runtime/audit");
        std::fs::create_dir_all(&audit_dir).unwrap();

        // Create git repo for test
        let repo = git2::Repository::init(project_root).unwrap();
        let mut index = repo.index().unwrap();
        let tree_id = index.write_tree().unwrap();
        let _tree = repo.find_tree(tree_id).unwrap();
        let sig = repo.signature().unwrap();

        // 1. Failing test entry
        let entry1 = AuditEntry {
            timestamp_secs: 100,
            tool: "run_shell_command".to_string(),
            parameters: serde_json::json!({"command": "cargo test"}),
            result: serde_json::json!({"exit_code": 1}),
            duration_ms: 10,
        };

        // 2. Passing test entry
        let entry2 = AuditEntry {
            timestamp_secs: 200,
            tool: "run_shell_command".to_string(),
            parameters: serde_json::json!({"command": "cargo test"}),
            result: serde_json::json!({"exit_code": 0}),
            duration_ms: 10,
        };

        let log_path = audit_dir.join("audit.log");
        std::fs::write(
            &log_path,
            format!(
                "{}\n{}\n",
                serde_json::to_string(&entry1).unwrap(),
                serde_json::to_string(&entry2).unwrap()
            ),
        )
        .unwrap();

        // 3. Commit after pass
        std::fs::write(project_root.join("commit.txt"), "test").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("commit.txt")).unwrap();
        let tree_id = index.write_tree().unwrap();
        let _tree = repo.find_tree(tree_id).unwrap();
        let _ = repo
            .commit(Some("HEAD"), &sig, &sig, "feat(T01): test", &_tree, &[])
            .unwrap();

        let validator = ProtocolValidator::new(project_root, &forge_dir);
        assert!(validator.validate("T01", "cargo test").is_ok());

        // 4. Test missing log
        std::fs::remove_file(&log_path).unwrap();
        assert!(validator.validate("T01", "cargo test").is_err());

        // 5. Test command mismatch
        let log_path = audit_dir.join("audit.log");
        std::fs::write(&log_path, serde_json::to_string(&entry2).unwrap()).unwrap();
        assert!(validator.validate("T01", "other").is_err());
    }
}
