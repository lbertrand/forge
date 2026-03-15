use anyhow::{Result, anyhow};
use std::path::Path;

#[derive(serde::Serialize, Debug, PartialEq, Clone, Default)]
pub struct CoverageReport {
    pub total_lines: usize,
    pub covered_lines: usize,
    pub percentage: f64,
}

pub struct CoverageValidator;

impl CoverageValidator {
    pub fn parse_lcov(path: &Path) -> Result<CoverageReport> {
        if !path.exists() {
            return Err(anyhow!("Coverage report not found: {:?}", path));
        }
        let content = std::fs::read_to_string(path)?;
        let mut total_lines = 0;
        let mut covered_lines = 0;

        for line in content.lines() {
            if let Some(stripped) = line.strip_prefix("LF:") {
                total_lines += stripped.parse::<usize>().unwrap_or(0);
            } else if let Some(stripped) = line.strip_prefix("LH:") {
                covered_lines += stripped.parse::<usize>().unwrap_or(0);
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

#[derive(serde::Serialize, Debug, PartialEq, Clone, Default)]
pub struct MutationReport {
    pub total_mutants: usize,
    pub caught: usize,
    pub missed: usize,
    pub percentage: f64,
}

pub struct MutationValidator;

impl MutationValidator {
    pub fn parse_summary(path: &Path) -> Result<MutationReport> {
        if !path.exists() {
            return Err(anyhow!("Mutation report not found: {:?}", path));
        }
        let content = std::fs::read_to_string(path)?;
        let data: serde_json::Value = serde_json::from_str(&content)?;

        let total = data["total_mutants"]
            .as_u64()
            .ok_or_else(|| anyhow!("missing total_mutants"))? as usize;
        let caught = data["caught"]
            .as_u64()
            .ok_or_else(|| anyhow!("missing caught"))? as usize;
        let missed = data["missed"].as_u64().unwrap_or(0) as usize;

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
