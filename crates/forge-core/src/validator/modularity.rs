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
    pub fn check_file_health(
        path: &Path,
        limit: usize,
        test_limit: usize,
    ) -> Result<ModularityReport> {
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

        let is_test = {
            let has_test_dir = path.components().any(|c| {
                if let std::path::Component::Normal(s) = c {
                    let s = s.to_string_lossy();
                    s == "tests" || s == "property_tests"
                } else {
                    false
                }
            });

            let has_test_filename = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| {
                    n.ends_with("_test.rs")
                        || n.ends_with("_tests.rs")
                        || n == "test.rs"
                        || n == "tests.rs"
                })
                .unwrap_or(false);

            has_test_dir || has_test_filename
        };

        let effective_limit = if is_test { test_limit } else { limit };

        if line_count > effective_limit {
            anyhow::bail!(
                "SCALPEL modularity violation: File {:?} has {} lines (Limit: {}). Decomposition required (RE-33).",
                path,
                line_count,
                effective_limit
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
