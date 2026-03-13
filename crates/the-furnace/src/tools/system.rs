use crate::tools::{tool_error, tool_result};
use forge_core::registry;
use forge_core::sync::SyncTool;
use std::path::Path;

pub fn list_tools() -> serde_json::Value {
    serde_json::json!({
        "tools": [
            {
                "name": "facility_sync",
                "description": "Synchronize entire facility registry",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "facility_set_phase",
                "description": "Set the global project phase",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "phase": { "type": "string" }
                    },
                    "required": ["phase"]
                }
            },
            {
                "name": "check_module_health",
                "description": "Report on module health metrics (line count, symbol density) to verify SCALPEL compliance.",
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
) -> serde_json::Value {
    match name {
        "facility_sync" => {
            let sync_tool = SyncTool::new(project_root);
            match sync_tool.sync() {
                Ok(_) => tool_result("Facility synchronization complete"),
                Err(e) => tool_error(format!("Synchronization failure: {}", e)),
            }
        }
        "facility_set_phase" => {
            let phase_str = arguments["phase"].as_str().unwrap_or_default();
            let phase = match serde_json::from_value(serde_json::json!(phase_str)) {
                Ok(p) => p,
                Err(_) => return tool_error(format!("Invalid phase: {}", phase_str)),
            };

            let manifest_path = project_root.join("forge/registry/manifest.json");
            match registry::read_manifest(&manifest_path) {
                Ok(mut manifest) => {
                    manifest.status = phase;
                    match registry::write_manifest(&manifest_path, &manifest) {
                        Ok(_) => tool_result(format!("Project phase updated to {:?}", phase)),
                        Err(e) => tool_error(format!("Failed to write manifest: {}", e)),
                    }
                }
                Err(e) => tool_error(format!("Failed to read manifest: {}", e)),
            }
        }
        "check_module_health" => {
            let path_str = arguments["path"].as_str().unwrap_or_default();
            let full_path = project_root.join(path_str);

            if !full_path.exists() {
                return tool_error(format!("File not found: {}", path_str));
            }

            match std::fs::read_to_string(&full_path) {
                Ok(content) => {
                    let line_count = content.lines().count();
                    // Simple symbol density check (Rust-biased)
                    let struct_count = content.matches("struct ").count();
                    let enum_count = content.matches("enum ").count();
                    let fn_count = content.matches("fn ").count();
                    let impl_count = content.matches("impl ").count();

                    tool_result(serde_json::json!({
                        "path": path_str,
                        "metrics": {
                            "line_count": line_count,
                            "symbol_stats": {
                                "structs": struct_count,
                                "enums": enum_count,
                                "functions": fn_count,
                                "impls": impl_count
                            }
                        }
                    }))
                }
                Err(e) => tool_error(format!("Error reading file: {}", e)),
            }
        }
        _ => tool_error(format!("Unknown system tool: {}", name)),
    }
}
