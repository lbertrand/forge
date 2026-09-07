use crate::tools::{tool_error, tool_result};
use forge_core::validator::{
    CoverageValidator, ModularityValidator, MutationValidator, PurityValidator,
    SpecificationValidator,
};
use serde::Serialize;
use std::path::Path;
use tokio::process::Command;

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
                "description": "Verify SCALPEL modularity compliance (file size, responsibility) and provide detailed health metrics.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "The path to the source file to verify." }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "run_quality_gates",
                "description": "Run all mandated quality gates defined in the manifest in parallel. Returns a structured report.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            }
        ]
    })
}

fn resolve_scoped_path(project_root: &Path, scope: Option<&str>, path_str: &str) -> std::path::PathBuf {
    let rel = path_str.trim_start_matches('/');
    if let Some(scope_id) = scope {
        let ws_root = project_root.join("forge/_runtime/workspaces").join(scope_id);
        if ws_root.exists() {
            let candidate = ws_root.join(rel);
            if candidate.exists() {
                return candidate;
            }
            if !path_str.contains('/') {
                for entry in walkdir::WalkDir::new(&ws_root).into_iter().filter_map(Result::ok) {
                    if entry.file_type().is_file() && entry.file_name() == std::ffi::OsStr::new(path_str) {
                        return entry.into_path();
                    }
                }
            }
        }
    }
    let direct = project_root.join(rel);
    if direct.exists() {
        return direct;
    }
    if !path_str.contains('/') {
        for entry in walkdir::WalkDir::new(project_root).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() && entry.file_name() == std::ffi::OsStr::new(path_str) {
                return entry.into_path();
            }
        }
    }
    direct
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    _role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<String>,
) -> serde_json::Value {
    match name {
        "verify_ears" => {
            let Some(text) = arguments["text"].as_str() else {
                return tool_error("Missing required parameter: text");
            };
            match SpecificationValidator::verify_ears_requirement(text) {
                Ok(()) => tool_result("EARS syntax valid"),
                Err(e) => tool_error(format!("EARS syntax error: {e}")),
            }
        }
        "verify_bdd" => {
            let Some(text) = arguments["text"].as_str() else {
                return tool_error("Missing required parameter: text");
            };
            match SpecificationValidator::verify_bdd_scenario(text) {
                Ok(()) => tool_result("BDD scenario valid"),
                Err(e) => tool_error(format!("BDD scenario error: {e}")),
            }
        }
        "verify_coverage" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let path = resolve_scoped_path(project_root, scope.as_deref(), path_str);
            match CoverageValidator::parse_lcov(&path) {
                Ok(report) => tool_result(format!("Coverage verified: {}%", report.percentage)),
                Err(e) => tool_result(format!("Coverage report error: {e}")),
            }
        }
        "verify_mutation" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let path = resolve_scoped_path(project_root, scope.as_deref(), path_str);
            match MutationValidator::parse_summary(&path) {
                Ok(report) => {
                    tool_result(format!("Mutation score verified: {}%", report.percentage))
                }
                Err(e) => tool_result(format!("Mutation report error: {e}")),
            }
        }
        "verify_purity" => match PurityValidator::check(project_root, scope.as_deref()) {
            Ok(()) => tool_result("Pure Core verified"),
            Err(e) => tool_error(format!("Purity Violation: {e}")),
        },
        "verify_modularity" => {
            let Some(path_str) = arguments["path"].as_str() else {
                return tool_error("Missing required parameter: path");
            };
            let full_path = resolve_scoped_path(project_root, scope.as_deref(), path_str);
            if !full_path.exists() {
                return tool_error("File not found");
            }

            let manifest_path = project_root.join("forge/registry/manifest.json");
            let (limit, test_limit, test_directories, test_filename_markers) = if let Ok(m) =
                forge_core::registry::manifest::read_manifest(&manifest_path, scope.as_deref())
            {
                (
                    m.config.modularity.max_file_lines,
                    m.config.modularity.max_test_file_lines,
                    m.config.modularity.test_directories,
                    m.config.modularity.test_filename_markers,
                )
            } else {
                (
                    500,
                    1500,
                    forge_core::registry::manifest::default_test_directories(),
                    forge_core::registry::manifest::default_test_filename_markers(),
                )
            };

            match ModularityValidator::check_file_health(
                &full_path,
                limit,
                test_limit,
                &test_directories,
                &test_filename_markers,
            ) {
                Ok(report) => tool_result(report),
                Err(e) => tool_error(format!("Modularity analysis failure: {e}")),
            }
        }
        "run_quality_gates" => {
            let manifest_path = project_root.join("forge/registry/manifest.json");
            let manifest = match forge_core::registry::manifest::read_manifest(
                &manifest_path,
                scope.as_deref(),
            ) {
                Ok(m) => m,
                Err(e) => return tool_error(format!("Failed to read manifest: {e}")),
            };

            let mut report = OrchestratorReport {
                gates: std::collections::HashMap::new(),
                overall_status: "PASS".to_string(),
            };

            let execution_dir = if let Some(scope_id) = scope.as_deref() {
                let ws = project_root.join("forge/_runtime/workspaces").join(scope_id);
                if ws.exists() {
                    ws
                } else {
                    project_root.to_path_buf()
                }
            } else {
                project_root.to_path_buf()
            };

            for (gate_name, gate_config) in manifest.config.gates {
                if gate_config.command == "NOT MANDATED" {
                    continue;
                }
                let command_str = &gate_config.command;
                let output = if cfg!(target_os = "windows") {
                    Command::new("cmd")
                        .arg("/C")
                        .arg(command_str)
                        .current_dir(&execution_dir)
                        .output()
                        .await
                } else {
                    Command::new("sh")
                        .arg("-c")
                        .arg(command_str)
                        .current_dir(&execution_dir)
                        .output()
                        .await
                };

                match output {
                    Ok(out) => {
                        let status = if out.status.success() { "PASS" } else { "FAIL" };
                        if !out.status.success() {
                            report.overall_status = "FAIL".to_string();
                        }
                        let combined_output = format!(
                            "{}\n{}",
                            String::from_utf8_lossy(&out.stdout),
                            String::from_utf8_lossy(&out.stderr)
                        );
                        let truncated_output = if combined_output.len() > 5000 {
                            format!(
                                "... [TRUNCATED] ...\n{}",
                                &combined_output[combined_output.len() - 5000..]
                            )
                        } else {
                            combined_output
                        };

                        report.gates.insert(
                            gate_name,
                            GateResult {
                                status: status.to_string(),
                                exit_code: out.status.code(),
                                output: truncated_output,
                            },
                        );
                    }
                    Err(e) => {
                        report.overall_status = "FAIL".to_string();
                        report.gates.insert(
                            gate_name,
                            GateResult {
                                status: "ERROR".to_string(),
                                exit_code: None,
                                output: format!("Failed to execute command: {e}"),
                            },
                        );
                    }
                }
            }

            tool_result(report)
        }
        _ => tool_error(format!("Unknown verification tool: {name}")),
    }
}

#[derive(Serialize)]
struct GateResult {
    status: String,
    exit_code: Option<i32>,
    output: String,
}

#[derive(Serialize)]
struct OrchestratorReport {
    gates: std::collections::HashMap<String, GateResult>,
    overall_status: String,
}
