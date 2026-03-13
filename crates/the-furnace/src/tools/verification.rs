use crate::tools::{tool_error, tool_result};
use forge_core::pure::ears_parser::validate_ears_syntax;
use forge_core::validator::{CoverageValidator, MutationValidator, PurityValidator};
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "ears_validate",
                "description": "Validate EARS syntax",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "coverage_check",
                "description": "Check LCOV coverage report",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "mutation_check",
                "description": "Check mutation test results",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "purity_check",
                "description": "Check core module purity",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            }
        ]
    })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
) -> serde_json::Value {
    match name {
        "ears_validate" => {
            let text = arguments["text"].as_str().unwrap_or_default();
            match validate_ears_syntax(text) {
                Ok(_) => tool_result("EARS syntax valid"),
                Err(e) => tool_error(format!("EARS syntax error: {}", e)),
            }
        }
        "coverage_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(format!("Coverage verified: {}%", report.percentage)),
                Err(e) => tool_result(format!("Coverage report error: {}", e)),
            }
        }
        "mutation_check" => {
            let path = project_root.join(arguments["path"].as_str().unwrap_or_default());
            match MutationValidator::parse_summary(&path) {
                Ok(report) => {
                    tool_result(format!("Mutation score verified: {}%", report.percentage))
                }
                Err(e) => tool_result(format!("Mutation report error: {}", e)),
            }
        }
        "purity_check" => match PurityValidator::check(project_root) {
            Ok(_) => tool_result("Pure Core verified"),
            Err(e) => tool_error(format!("Purity Violation: {}", e)),
        },
        _ => tool_error(format!("Unknown verification tool: {}", name)),
    }
}
