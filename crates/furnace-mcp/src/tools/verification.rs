use crate::tools::{tool_error, tool_result};
use forge_core::validator::{
    CoverageValidator, ModularityValidator, MutationValidator, PurityValidator,
    SpecificationValidator,
};
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "verify_ears",
                "description": "Verify strict EARS syntax compliance",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "verify_bdd",
                "description": "Verify GIVEN/WHEN/THEN BDD scenario completeness",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "verify_coverage",
                "description": "Verify aggregate line coverage from LCOV reports",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "verify_mutation",
                "description": "Verify test suite efficacy via mutation testing reports",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "verify_purity",
                "description": "Verify that Pure Core modules contain no side-effecting imports",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "verify_modularity",
                "description": "Verify SCALPEL modularity compliance (file size, responsibility).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }
        ]
    })
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    _role: Option<forge_core::pure::task_machine::role::AgentRole>,
    _scope: Option<String>,
) -> serde_json::Value {
    match name {
        "verify_ears" => {
            let Some(text) = arguments["text"].as_str() else {
                return tool_error("Missing required parameter: text");
            };
            match SpecificationValidator::verify_ears_requirement(text) {
                Ok(_) => tool_result("EARS syntax valid"),
                Err(e) => tool_error(format!("EARS syntax error: {}", e)),
            }
        }
        "verify_bdd" => {
            let Some(text) = arguments["text"].as_str() else {
                return tool_error("Missing required parameter: text");
            };
            match SpecificationValidator::verify_bdd_scenario(text) {
                Ok(_) => tool_result("BDD scenario valid"),
                Err(e) => tool_error(format!("BDD scenario error: {}", e)),
            }
        }
        "verify_coverage" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let path = project_root.join(path_str);
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(format!("Coverage verified: {}%", report.percentage)),
                Err(e) => tool_result(format!("Coverage report error: {}", e)),
            }
        }
        "verify_mutation" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let path = project_root.join(path_str);
            match MutationValidator::parse_summary(&path) {
                Ok(report) => {
                    tool_result(format!("Mutation score verified: {}%", report.percentage))
                }
                Err(e) => tool_result(format!("Mutation report error: {}", e)),
            }
        }
        "verify_purity" => match PurityValidator::check(project_root) {
            Ok(_) => tool_result("Pure Core verified"),
            Err(e) => tool_error(format!("Purity Violation: {}", e)),
        },
        "verify_modularity" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let full_path = project_root.join(path_str);

            let manifest_path = project_root.join("forge/registry/manifest.json");
            let (limit, test_limit) =
                if let Ok(m) = forge_core::registry::read_manifest(&manifest_path) {
                    (
                        m.config.modularity.max_file_lines,
                        m.config.modularity.max_test_file_lines,
                    )
                } else {
                    (500, 1500)
                };

            match ModularityValidator::check_file_health(&full_path, limit, test_limit) {
                Ok(_) => tool_result("Modularity verified"),
                Err(e) => tool_error(format!("Modularity Violation: {}", e)),
            }
        }
        _ => tool_error(format!("Unknown verification tool: {}", name)),
    }
}
