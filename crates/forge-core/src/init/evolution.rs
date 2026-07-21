use crate::init::assets::{AGENTS, CORE_ASSETS, SCHEMAS, TEMPLATES};
use crate::registry;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn evolve(path: &Path) -> Result<()> {
    migrate_legacy_files(path)?;
    override_asset_directories(path)?;
    sync_core_assets(path)?;
    update_furnace_mcp_config(path)?;
    setup_agents_symlink(path)?;

    // 5. Update Manifest with latest standard fields (non-destructive)
    let manifest_json = path.join("forge/registry/manifest.json");

    if manifest_json.exists() {
        patch_manifest(manifest_json)?;
    }

    Ok(())
}

fn migrate_legacy_files(path: &Path) -> Result<()> {
    // Migration: Move legacy files to forge/assets/
    let legacy_forge_md = path.join("forge/FORGE.md");
    let facility_md_path = path.join("forge/assets/facility.md");
    if legacy_forge_md.exists() {
        if !facility_md_path.exists() {
            if let Some(parent) = facility_md_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::rename(&legacy_forge_md, &facility_md_path)?;
        } else {
            let _ = std::fs::remove_file(&legacy_forge_md);
        }
    }

    let legacy_protocol_md = path.join("forge/protocol.md");
    let protocol_md_path = path.join("forge/assets/protocol.md");
    if legacy_protocol_md.exists() {
        if !protocol_md_path.exists() {
            if let Some(parent) = protocol_md_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::rename(&legacy_protocol_md, &protocol_md_path)?;
        } else {
            let _ = std::fs::remove_file(&legacy_protocol_md);
        }
    }
    Ok(())
}

fn override_asset_directories(path: &Path) -> Result<()> {
    // 1. Force update/create agents (Full Override)
    let agent_dir = path.join("forge/assets/agents");
    std::fs::create_dir_all(&agent_dir)?;
    for (name, content) in AGENTS {
        std::fs::write(agent_dir.join(name), content)?;

        // Also register as custom agent in AGY native directory structure
        let persona_name = name.strip_suffix(".md").unwrap_or(name);
        let display_name = match persona_name {
            "foreman" => "Foreman",
            "smith" => "Smith",
            "inspector" => "Inspector",
            "auditor" => "Auditor",
            "chief" => "Chief",
            "analyst" => "Analyst",
            "integrator" => "Integrator",
            "planner" => "Planner",
            _ => persona_name,
        };

        let agent_json = serde_json::json!({
            "name": persona_name,
            "displayName": display_name,
            "description": format!("Forge agent role: {}", display_name),
            "hidden": false,
            "config": {
                "customAgent": {
                    "systemPromptSections": [
                        {
                            "title": "System Instructions",
                            "content": content
                        }
                    ],
                    "toolNames": ["*"]
                },
                "customAgentSpec": {
                    "customAgent": {
                        "systemPromptSections": [
                            {
                                "title": "System Instructions",
                                "content": content
                            }
                        ],
                        "toolNames": ["*"]
                    }
                }
            }
        });

        let agy_agent_dir = path.join(".agents/agents").join(persona_name);
        std::fs::create_dir_all(&agy_agent_dir)?;
        std::fs::write(
            agy_agent_dir.join("agent.json"),
            serde_json::to_string_pretty(&agent_json)?,
        )?;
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
            // Ensure Lessons block exists and has default content if missing
            ensure_block(
                &asset_path,
                "# --- BEGIN FORGE LESSONS ---",
                "# --- END FORGE LESSONS ---",
                "# This block is automatically updated by the Governor upon Director approval.\n# Validated patterns and recurring technical/procedural insights are hardened here.",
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
    let furnace_exe = crate::test_utils::get_furnace_bin();
    if let Some(exe) = furnace_exe {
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

        let servers = settings
            .as_object_mut()
            .unwrap()
            .entry("mcpServers")
            .or_insert(serde_json::json!({}));
        servers.as_object_mut().unwrap().insert(
            "furnace".to_string(),
            serde_json::json!({
                "command": exe.to_string_lossy(),
                "args": ["--stdio"]
            }),
        );

        std::fs::write(&settings_path, serde_json::to_string_pretty(&settings)?)?;
    }
    Ok(())
}

fn setup_agents_symlink(path: &Path) -> Result<()> {
    // 4b. Create symlinks for AGENTS.md pointing to forge/assets/facility.md for auto-loading support
    let forge_md_target = "forge/assets/facility.md";

    // Explicitly clean up legacy GEMINI.md if it exists
    let legacy_gemini = path.join("GEMINI.md");
    if legacy_gemini.exists() || std::fs::symlink_metadata(&legacy_gemini).is_ok() {
        let _ = std::fs::remove_file(&legacy_gemini);
    }

    let link_path = path.join("AGENTS.md");
    if link_path.exists() || std::fs::symlink_metadata(&link_path).is_ok() {
        let _ = std::fs::remove_file(&link_path);
    }

    let symlink_res = symlink(forge_md_target, &link_path);

    if symlink_res.is_err() {
        // Fallback to copying content if symlinking is not allowed / supported
        if let Ok(content) = std::fs::read_to_string(path.join(forge_md_target)) {
            let _ = std::fs::write(&link_path, content);
        }
    }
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

pub fn ensure_block(path: &Path, start: &str, end: &str, default: &str) -> Result<()> {
    let content = std::fs::read_to_string(path)?;
    if content.contains(start) && content.contains(end) {
        return Ok(());
    }

    let mut new_content = content.clone();
    if !new_content.ends_with('\n') && !new_content.is_empty() {
        new_content.push('\n');
    }
    new_content.push('\n');
    new_content.push_str(start);
    new_content.push('\n');
    new_content.push_str(default);
    new_content.push('\n');
    new_content.push_str(end);
    new_content.push('\n');

    std::fs::write(path, new_content)?;
    Ok(())
}

#[cfg(test)]
thread_local! {
    pub static SYMLINK_FAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn symlink<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> std::io::Result<()> {
    if SYMLINK_FAIL.with(|fail_cell| fail_cell.get()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "mocked symlink failure",
        ));
    }
    std::os::unix::fs::symlink(original, link)
}

#[cfg(not(test))]
fn symlink<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> std::io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}
