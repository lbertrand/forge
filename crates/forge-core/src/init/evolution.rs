use crate::init::assets::{AGENTS, CORE_ASSETS};
use crate::registry;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn evolve(path: &Path) -> Result<()> {
    // 1. Force update agents
    let agent_dir = path.join("forge/assets/agents");
    if agent_dir.exists() {
        for (name, content) in AGENTS {
            std::fs::write(agent_dir.join(name), content)?;
        }
    }

    // 2. Patch Forge Block in protocol.md and GEMINI.md
    for (name, content) in CORE_ASSETS {
        let asset_path = path.join(name);
        if asset_path.exists() {
            patch_forge_block(asset_path, content)?;
        }
    }

    // 3. Update the-furnace in settings.json
    let furnace_exe = crate::test_utils::get_the_furnace_bin();
    if let Some(exe) = furnace_exe {
        let settings_path = path.join(".gemini/settings.json");
        if let Some(parent) = settings_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut settings: serde_json::Value = if settings_path.exists() {
            let content = std::fs::read_to_string(&settings_path)?;
            serde_json::from_str(&content).unwrap_or_else(|_| serde_json::json!({}))
        } else {
            serde_json::json!({})
        };

        let servers = settings
            .as_object_mut()
            .unwrap()
            .entry("mcpServers")
            .or_insert(serde_json::json!({}));
        servers.as_object_mut().unwrap().insert(
            "the-furnace".to_string(),
            serde_json::json!({
                "command": exe.to_string_lossy(),
                "args": ["--stdio"]
            }),
        );

        std::fs::write(&settings_path, serde_json::to_string_pretty(&settings)?)?;
    }

    // 4. Update Manifest with latest standard fields (non-destructive)
    let manifest_json = path.join("forge/registry/manifest.json");
    let manifest_toon = path.join("forge/registry/manifest.toon");

    if manifest_toon.exists() {
        patch_manifest(manifest_toon)?;
    } else if manifest_json.exists() {
        patch_manifest(manifest_json)?;
    }

    Ok(())
}

pub fn patch_manifest(path: PathBuf) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let manifest = registry::read_manifest(&path)?;
    let mut updated = manifest.clone();

    // Ensure all standard gates exist
    let standard_gates = vec![
        "coverage",
        "formal_verification",
        "mutation_testing",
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

pub fn patch_forge_block(path: PathBuf, source_content: &str) -> Result<()> {
    let target_content = std::fs::read_to_string(&path)?;

    // Extract block from source
    let payload = extract_block(
        source_content,
        "# --- BEGIN FORGE BLOCK ---",
        "# --- END FORGE BLOCK ---",
    );
    if payload.is_empty() {
        return Ok(());
    }

    let start_marker = "# --- BEGIN FORGE BLOCK ---";
    let end_marker = "# --- END FORGE BLOCK ---";

    if let Some(start_idx) = target_content.find(start_marker)
        && let Some(end_idx) = target_content.find(end_marker)
    {
        let mut new_content = String::new();
        new_content.push_str(&target_content[..start_idx]);
        new_content.push_str(start_marker);
        new_content.push('\n');
        new_content.push_str(payload);
        new_content.push('\n');
        new_content.push_str(end_marker);
        new_content.push_str(&target_content[end_idx + end_marker.len()..]);

        if new_content != target_content {
            std::fs::write(path, new_content)?;
        }
    } else {
        // If block doesn't exist, we prepend it carefully or append
        // For protocol.md we prepend, for GEMINI.md we append
        let mut new_content = String::new();
        if path.to_string_lossy().contains("protocol.md") {
            new_content.push_str(start_marker);
            new_content.push('\n');
            new_content.push_str(payload);
            new_content.push('\n');
            new_content.push_str(end_marker);
            new_content.push('\n');
            new_content.push_str(&target_content);
        } else {
            new_content.push_str(&target_content);
            if !target_content.ends_with('\n') && !target_content.is_empty() {
                new_content.push('\n');
            }
            new_content.push_str(start_marker);
            new_content.push('\n');
            new_content.push_str(payload);
            new_content.push('\n');
            new_content.push_str(end_marker);
            new_content.push('\n');
        }
        std::fs::write(path, new_content)?;
    }

    Ok(())
}

pub fn extract_block<'a>(content: &'a str, start: &str, end: &str) -> &'a str {
    if let Some(start_idx) = content.find(start)
        && let Some(end_idx) = content.find(end)
        && start_idx < end_idx
    {
        content[start_idx + start.len()..end_idx].trim()
    } else {
        ""
    }
}
