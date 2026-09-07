use crate::init::assets::{AGENTS, CORE_ASSETS, SCHEMAS, TEMPLATES};
use crate::registry;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn evolve(path: &Path) -> Result<()> {
    override_asset_directories(path)?;
    sync_core_assets(path)?;
    update_furnace_mcp_config(path)?;

    // 5. Update Manifest with latest standard fields (non-destructive)
    let manifest_json = path.join("forge/registry/manifest.json");

    if manifest_json.exists() {
        patch_manifest(manifest_json)?;
    }

    Ok(())
}

pub fn restore_assets(path: &Path) -> Result<()> {
    override_asset_directories(path)?;
    sync_core_assets(path)?;
    update_furnace_mcp_config(path)?;
    Ok(())
}
fn override_asset_directories(path: &Path) -> Result<()> {
    // 1. Force update/create agents (Full Override)
    let agent_dir = path.join("forge/assets/agents");
    std::fs::create_dir_all(&agent_dir)?;
    for (name, content) in AGENTS {
        std::fs::write(agent_dir.join(name), content)?;
    }

    // 2. Force update/create templates (Full Override)
    let template_dir = path.join("forge/assets/templates");
    std::fs::create_dir_all(&template_dir)?;
    for (name, content) in TEMPLATES {
        let asset_path = path.join(name);
        if let Some(parent) = asset_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(asset_path, content)?;
    }

    // 3. Force update/create schemas (Full Override)
    let schema_dir = path.join("forge/assets/schemas");
    std::fs::create_dir_all(&schema_dir)?;
    for (name, content) in SCHEMAS {
        std::fs::write(schema_dir.join(name), content)?;
    }
    Ok(())
}

fn sync_core_assets(path: &Path) -> Result<()> {
    // 4. Sync Core Assets (protocol.md is a full override, AGENTS.md and .gitignore are patched blocks)
    for (name, content) in CORE_ASSETS {
        let asset_path = path.join(name);
        if let Some(parent) = asset_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        if name.contains("protocol.md") {
            // Full override for the protocol
            std::fs::write(&asset_path, content)?;
        } else if *name == "forge/assets/facility.md" {
            // Ensure file exists for patching
            if !asset_path.exists() {
                std::fs::write(&asset_path, "")?;
            }
            // Patch the Forge Block (content is the raw payload from template)
            patch_file_block(
                &asset_path,
                content,
                "# --- BEGIN FORGE BLOCK ---",
                "# --- END FORGE BLOCK ---",
            )?;
        } else if *name == ".gitignore" {
            // Ensure file exists for patching
            if !asset_path.exists() {
                std::fs::write(&asset_path, "")?;
            }
            // Follow the same block-level patching for .gitignore
            patch_file_block(
                &asset_path,
                content,
                "# --- BEGIN FORGE BLOCK ---",
                "# --- END FORGE BLOCK ---",
            )?;
        }
    }
    Ok(())
}

fn update_furnace_mcp_config(path: &Path) -> Result<()> {
    // 4. Update furnace in settings/config for antigravity
    let settings_path = path.join(".agents/mcp_config.json");
    if let Some(parent) = settings_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut settings: serde_json::Value = if settings_path.exists() {
        let content = std::fs::read_to_string(&settings_path)?;
        serde_json::from_str(&content).unwrap_or_else(|_| serde_json::json!({}))
    } else {
        serde_json::json!({})
    };

    let eager_tools = vec![
        "read_manifest",
        "read_gates",
        "read_specification",
        "write_specification",
        "read_blueprint",
        "write_blueprint",
        "read_task_definition",
        "write_task_definition",
        "transition_task",
        "industrial_merge",
        "add_worktree",
        "remove_worktree",
        "prune_worktree",
        "sanitize",
        "verify_ears",
        "verify_bdd",
        "verify_coverage",
        "verify_purity",
        "verify_modularity",
        "sync_facility",
        "read_pulse",
        "patch_pulse",
        "transition_pulse_phase",
        "read_crisis",
        "patch_crisis",
        "read_audit_log",
        "read_findings",
        "append_finding",
        "append_audit",
    ];

    let servers = settings
        .as_object_mut()
        .unwrap()
        .entry("mcpServers")
        .or_insert(serde_json::json!({}));
    servers.as_object_mut().unwrap().insert(
        "furnace".to_string(),
        serde_json::json!({
            "command": "furnace",
            "args": ["--stdio"],
            "tools": {
                "eager": eager_tools
            }
        }),
    );

    std::fs::write(&settings_path, serde_json::to_string_pretty(&settings)?)?;
    Ok(())
}

pub fn patch_manifest(path: PathBuf) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let manifest = registry::read_manifest(&path, None)?;
    let mut updated = manifest.clone();

    // Ensure all standard gates exist
    let standard_gates = vec![
        "coverage",
        "formal_verification",
        "mutation_testing",
        "risk_analysis",
        "static_analysis",
        "style",
        "test",
    ];
    for gate in standard_gates {
        let mut def = registry::GateDefinition {
            command: "NOT MANDATED".to_string(),
            ..Default::default()
        };
        if gate == "coverage" {
            def.threshold = Some(95.0);
        }
        updated.config.gates.entry(gate.to_string()).or_insert(def);
    }

    // Initialize modularity if missing
    if updated.config.modularity.max_file_lines == 0 {
        updated.config.modularity.max_file_lines = 500;
    }

    if updated != manifest {
        registry::write_manifest(&path, &updated)?;
    }
    Ok(())
}

pub fn extract_block(content: &str, start_marker: &str, end_marker: &str) -> String {
    if let Some(start_idx) = content.find(start_marker)
        && let Some(end_idx) = content.find(end_marker)
        && start_idx < end_idx
    {
        content[start_idx + start_marker.len()..end_idx]
            .trim()
            .to_string()
    } else {
        String::new()
    }
}

pub fn patch_file_block(
    path: &Path,
    payload: &str,
    start_marker: &str,
    end_marker: &str,
) -> Result<()> {
    let target_content = std::fs::read_to_string(path)?;

    if let Some(start_idx) = target_content.find(start_marker)
        && let Some(end_idx) = target_content.find(end_marker)
    {
        let mut new_content = String::new();
        new_content.push_str(&target_content[..start_idx]);
        new_content.push_str(start_marker);
        new_content.push('\n');
        new_content.push_str(payload.trim());
        new_content.push('\n');
        new_content.push_str(end_marker);
        new_content.push_str(&target_content[end_idx + end_marker.len()..]);

        if new_content != target_content {
            std::fs::write(path, new_content)?;
        }
    } else {
        // Append block if missing (Gitignore principle)
        let mut new_content = target_content.clone();
        if !new_content.ends_with('\n') && !new_content.is_empty() {
            new_content.push('\n');
        }
        new_content.push('\n');
        new_content.push_str(start_marker);
        new_content.push('\n');
        new_content.push_str(payload.trim());
        new_content.push('\n');
        new_content.push_str(end_marker);
        new_content.push('\n');
        std::fs::write(path, new_content)?;
    }

    Ok(())
}
