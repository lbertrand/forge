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
                "description": "Verify strict EARS syntax compliance for a single requirement text, an entire specification file via specification_id, a blueprint file via (specification_id, blueprint_id), a task file via (specification_id, blueprint_id, task_id) or global_id, or a specific markdown file path. Requirement must begin with one of: Ubiquitous:, Event-driven:, State-driven:, Unwanted:, or Optional:",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "Specification ID (e.g. S0001) to verify all EARS requirements in its specification.md, or paired with blueprint_id / task_id" },
                        "blueprint_id": { "type": "string", "description": "Blueprint ID (e.g. B001) paired with specification_id, or paired with task_id" },
                        "task_id": { "type": "string", "description": "Task ID (e.g. T01) paired with specification_id and blueprint_id" },
                        "global_id": { "type": "string", "description": "Global ID (e.g. S0001, S0001-B001, or S0001-B001-T01)" },
                        "path": { "type": "string", "description": "Relative path to a markdown file (e.g. forge/registry/vision.md) to verify" },
                        "text": { "type": "string", "description": "Single requirement text to verify" }
                    }
                }
            },
            {
                "name": "verify_bdd",
                "description": "Verify GIVEN/WHEN/THEN BDD scenario completeness for a single scenario text, an entire specification file via specification_id, a blueprint file via (specification_id, blueprint_id), a task file via (specification_id, blueprint_id, task_id) or global_id, or a specific markdown file path.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "specification_id": { "type": "string", "description": "Specification ID (e.g. S0001) to verify all BDD scenarios in its specification.md, or paired with blueprint_id / task_id" },
                        "blueprint_id": { "type": "string", "description": "Blueprint ID (e.g. B001) paired with specification_id, or paired with task_id" },
                        "task_id": { "type": "string", "description": "Task ID (e.g. T01) paired with specification_id and blueprint_id" },
                        "global_id": { "type": "string", "description": "Global ID (e.g. S0001, S0001-B001, or S0001-B001-T01)" },
                        "path": { "type": "string", "description": "Relative path to a markdown file (e.g. forge/registry/vision.md) to verify" },
                        "text": { "type": "string", "description": "Single BDD scenario text to verify" }
                    }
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
            }
        ]
    })
}

fn resolve_scoped_path(
    project_root: &Path,
    scope: Option<&str>,
    path_str: &str,
) -> std::path::PathBuf {
    let rel = path_str.trim_start_matches('/');
    if let Some(scope_id) = scope {
        let ws_root = project_root
            .join("forge/_runtime/workspaces")
            .join(scope_id);
        if ws_root.exists() {
            let candidate = ws_root.join(rel);
            if candidate.exists() {
                return candidate;
            }
            if !path_str.contains('/') {
                for entry in walkdir::WalkDir::new(&ws_root)
                    .into_iter()
                    .filter_map(Result::ok)
                {
                    if entry.file_type().is_file()
                        && entry.file_name() == std::ffi::OsStr::new(path_str)
                    {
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
        for entry in walkdir::WalkDir::new(project_root)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_file() && entry.file_name() == std::ffi::OsStr::new(path_str) {
                return entry.into_path();
            }
        }
    }
    direct
}

enum VerificationTarget {
    File {
        path: std::path::PathBuf,
        label: String,
    },
    Text(String),
}

fn resolve_target(
    arguments: &serde_json::Value,
    project_root: &Path,
    scope: Option<&str>,
) -> Result<VerificationTarget, String> {
    if let Some(text) = arguments["text"].as_str() {
        return Ok(VerificationTarget::Text(text.to_string()));
    }

    let spec_id = arguments["specification_id"].as_str();
    let bp_id = arguments["blueprint_id"].as_str();
    let task_id = arguments["task_id"].as_str();
    let gid_param = arguments["global_id"].as_str();

    let (s_id, b_id, t_id) = if let Some(gid) = gid_param {
        let parts: Vec<&str> = gid.split('-').collect();
        match parts.len() {
            1 => (Some(parts[0]), None, None),
            2 => (Some(parts[0]), Some(parts[1]), None),
            3 => (Some(parts[0]), Some(parts[1]), Some(parts[2])),
            _ => {
                return Err(format!(
                    "Invalid global_id format: '{gid}'. Expected Sxxx, Sxxx-Bxxx, or Sxxx-Bxxx-Txxx"
                ));
            }
        }
    } else {
        (spec_id, bp_id, task_id)
    };

    if let Some(t) = t_id {
        let (Some(s), Some(b)) = (s_id, b_id) else {
            return Err(
                "Missing 'specification_id' and 'blueprint_id' when 'task_id' is provided"
                    .to_string(),
            );
        };
        let t_clean = t.strip_suffix(".md").unwrap_or(t);
        let b_clean = b.strip_suffix(".md").unwrap_or(b);
        let rel_path =
            format!("forge/registry/specifications/{s}/blueprints/{b_clean}/tasks/{t_clean}.md");
        let full_path = resolve_scoped_path(project_root, scope, &rel_path);
        if !full_path.exists() {
            return Err(format!("Task file not found at {full_path:?}"));
        }
        let label = format!("{s}-{b_clean}-{t_clean}");
        return Ok(VerificationTarget::File {
            path: full_path,
            label,
        });
    }

    if let Some(b) = b_id {
        let Some(s) = s_id else {
            return Err("Missing 'specification_id' when 'blueprint_id' is provided".to_string());
        };
        let b_clean = b.strip_suffix(".md").unwrap_or(b);
        let rel_path =
            format!("forge/registry/specifications/{s}/blueprints/{b_clean}/blueprint.md");
        let full_path = resolve_scoped_path(project_root, scope, &rel_path);
        if !full_path.exists() {
            return Err(format!("Blueprint file not found at {full_path:?}"));
        }
        let label = format!("{s}-{b_clean}");
        return Ok(VerificationTarget::File {
            path: full_path,
            label,
        });
    }

    if let Some(s) = s_id {
        let rel_path = format!("forge/registry/specifications/{s}/specification.md");
        let full_path = resolve_scoped_path(project_root, scope, &rel_path);
        if !full_path.exists() {
            return Err(format!("Specification file not found at {full_path:?}"));
        }
        let label = s.to_string();
        return Ok(VerificationTarget::File {
            path: full_path,
            label,
        });
    }

    if let Some(path_str) = arguments["path"].as_str() {
        let full_path = resolve_scoped_path(project_root, scope, path_str);
        if !full_path.exists() {
            return Err(format!("File not found at {full_path:?}"));
        }
        return Ok(VerificationTarget::File {
            path: full_path,
            label: path_str.to_string(),
        });
    }

    Err(
        "Missing required parameter: provide 'specification_id', 'blueprint_id', 'task_id', 'global_id', 'path', or 'text'"
            .to_string(),
    )
}

pub async fn call_tool(
    name: &str,
    arguments: &serde_json::Value,
    project_root: &Path,
    _role: Option<forge_core::pure::task_machine::role::AgentRole>,
    scope: Option<String>,
) -> serde_json::Value {
    match name {
        "verify_ears" => match resolve_target(arguments, project_root, scope.as_deref()) {
            Ok(VerificationTarget::Text(text)) => {
                match SpecificationValidator::verify_ears_requirement(&text) {
                    Ok(()) => tool_result("EARS syntax valid"),
                    Err(e) => tool_error(format!("EARS syntax error: {e}")),
                }
            }
            Ok(VerificationTarget::File { path, label }) => {
                match SpecificationValidator::validate_markdown(&path, false, project_root) {
                    Ok(report) => {
                        if report.ears_warnings.is_empty() {
                            tool_result(format!("All EARS requirements valid in {label}"))
                        } else {
                            tool_error(format!(
                                "EARS syntax errors in {label}:\n{}",
                                report.ears_warnings.join("\n")
                            ))
                        }
                    }
                    Err(e) => tool_error(format!("Failed to validate {label}: {e}")),
                }
            }
            Err(e) => tool_error(e),
        },
        "verify_bdd" => match resolve_target(arguments, project_root, scope.as_deref()) {
            Ok(VerificationTarget::Text(text)) => {
                match SpecificationValidator::verify_bdd_scenario(&text) {
                    Ok(()) => tool_result("BDD scenario valid"),
                    Err(e) => tool_error(format!("BDD scenario error: {e}")),
                }
            }
            Ok(VerificationTarget::File { path, label }) => {
                match SpecificationValidator::validate_markdown(&path, false, project_root) {
                    Ok(report) => {
                        if report.bdd_warnings.is_empty() {
                            tool_result(format!("All BDD scenarios valid in {label}"))
                        } else {
                            tool_error(format!(
                                "BDD scenario errors in {label}:\n{}",
                                report.bdd_warnings.join("\n")
                            ))
                        }
                    }
                    Err(e) => tool_error(format!("Failed to validate {label}: {e}")),
                }
            }
            Err(e) => tool_error(e),
        },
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
        _ => tool_error(format!("Unknown verification tool: {name}")),
    }
}
