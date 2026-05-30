use crate::pure::ears_parser::validate_ears_syntax;
use anyhow::{Result, anyhow};
use std::path::Path;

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

                if (current_header
                    .to_lowercase()
                    .contains("functional requirements")
                    || current_header.to_lowercase().contains("ears requirements"))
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

                if (current_header.starts_with("## 3.")
                    || current_header.to_lowercase().contains("bdd scenarios"))
                    && (current_sub_header.is_empty()
                        || current_sub_header.contains("3.1")
                        || current_sub_header.to_lowercase().contains("edge case"))
                    && Self::verify_bdd_scenario(text).is_err()
                {
                    report.bdd_warnings.push(format!(
                        "Incomplete BDD scenario in [{}] at {} (line {})",
                        if current_sub_header.is_empty() {
                            &current_header
                        } else {
                            &current_sub_header
                        }
                        .trim_start_matches(['#', ' '])
                        .trim(),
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
                    if req.to_lowercase().contains("shall")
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

pub fn find_line_number(content: &str, target: &str) -> Option<usize> {
    for (idx, line) in content.lines().enumerate() {
        if line.contains(target) {
            return Some(idx + 1);
        }
    }
    None
}
