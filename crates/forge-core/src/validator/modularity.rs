use anyhow::{Result, anyhow};
use std::path::Path;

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
