use crate::registry::{self};
use std::path::{Path, PathBuf};
use std::process::Command;

const AGENTS: &[(&str, &str)] = &[
    (
        "analyst.md",
        include_str!("../../../forge/assets/agents/analyst.md"),
    ),
    (
        "auditor.md",
        include_str!("../../../forge/assets/agents/auditor.md"),
    ),
    (
        "chief.md",
        include_str!("../../../forge/assets/agents/chief.md"),
    ),
    (
        "foreman.md",
        include_str!("../../../forge/assets/agents/foreman.md"),
    ),
    (
        "inspector.md",
        include_str!("../../../forge/assets/agents/inspector.md"),
    ),
    (
        "planner.md",
        include_str!("../../../forge/assets/agents/planner.md"),
    ),
    (
        "smith.md",
        include_str!("../../../forge/assets/agents/smith.md"),
    ),
];

const CORE_ASSETS: &[(&str, &str)] = &[
    (
        "forge/protocol.md",
        include_str!("../../../forge/protocol.md"),
    ),
    ("GEMINI.md", include_str!("../../../GEMINI.md")),
    (
        ".gitignore",
        include_str!("../../../forge/templates/gitignore.template"),
    ),
];

const TEMPLATES: &[(&str, &str)] = &[
    (
        "forge/templates/vision.md.template",
        include_str!("../../../forge/templates/vision.md.template"),
    ),
    (
        "forge/templates/specification.md.template",
        include_str!("../../../forge/templates/specification.md.template"),
    ),
    (
        "forge/templates/blueprint.md.template",
        include_str!("../../../forge/templates/blueprint.md.template"),
    ),
    (
        "forge/templates/task.json.template",
        include_str!("../../../forge/templates/task.json.template"),
    ),
];

pub struct DependencyCheck {
    pub name: String,
    pub status: bool,
}

pub fn check_dependencies(path: &Path) -> Vec<DependencyCheck> {
    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = if manifest_path.exists() {
        registry::read_manifest(&manifest_path).ok()
    } else {
        None
    };

    if let Some(m) = manifest
        && let Some(stack) = m.config.stack
    {
        return stack
            .dependencies
            .into_iter()
            .map(|dep| {
                let status = Command::new(dep.cmd)
                    .args(dep.args)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);

                DependencyCheck {
                    name: dep.name,
                    status,
                }
            })
            .collect();
    }

    Vec::new() // No stack defined yet, nothing to check
}

pub fn bootstrap(path: &Path) -> anyhow::Result<()> {
    let dirs = vec![
        "forge/registry/blueprints",
        "forge/specifications",
        "forge/assets/agents",
        "forge/templates",
        ".gemini",
    ];

    for dir in dirs {
        std::fs::create_dir_all(path.join(dir))?;
    }

    // Add furnace as a persistent MCP server in settings.json
    let furnace_exe = crate::test_utils::get_the_furnace_bin();
    if let Some(exe) = furnace_exe {
        let settings = serde_json::json!({
            "mcpServers": {
                "the-furnace": {
                    "command": exe.to_string_lossy(),
                    "args": ["--stdio"]
                }
            }
        });
        std::fs::write(
            path.join(".gemini/settings.json"),
            serde_json::to_string_pretty(&settings)?,
        )?;
    }

    let manifest_path = path.join("forge/registry/manifest.json");
    if !manifest_path.exists() {
        std::fs::write(
            &manifest_path,
            r#"{
  "project": "New Forge Project",
  "version": "0.1.0",
  "config": {
    "gates": {
      "coverage": "NOT MANDATED",
      "formal_verification": "NOT MANDATED",
      "mutation_testing": "NOT MANDATED",
      "static_analysis": "NOT MANDATED",
      "style": "NOT MANDATED",
      "test": "NOT MANDATED"
    },
    "purity": {
      "pure_directories": [],
      "forbidden_patterns": [],
      "extensions": []
    },
    "stack": {
      "name": "Undefined Stack",
      "dependencies": []
    }
  },
  "specifications": []
}"#,
        )?;
    }

    for (name, content) in AGENTS {
        let agent_path = path.join("forge/assets/agents").join(name);
        if !agent_path.exists() {
            std::fs::write(agent_path, content)?;
        }
    }

    for (name, content) in CORE_ASSETS {
        let asset_path = path.join(name);
        if let Some(parent) = asset_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if !asset_path.exists() {
            std::fs::write(asset_path, content)?;
        }
    }

    for (name, content) in TEMPLATES {
        let template_path = path.join(name);
        if let Some(parent) = template_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if !template_path.exists() {
            std::fs::write(template_path, content)?;
        }
    }

    Ok(())
}

/// Facility Evolution: Synchronize existing projects with latest facility assets
pub fn evolve(path: &Path) -> anyhow::Result<()> {
    // 1. Force update agents
    let agent_dir = path.join("forge/assets/agents");
    std::fs::create_dir_all(&agent_dir)?;
    for (name, content) in AGENTS {
        std::fs::write(agent_dir.join(name), content)?;
    }

    // 2. Force update templates
    let template_dir = path.join("forge/templates");
    std::fs::create_dir_all(&template_dir)?;
    for (name, content) in TEMPLATES {
        std::fs::write(path.join(name), content)?;
    }

    // 3. Force update protocol
    let protocol_path = path.join("forge/protocol.md");
    if let Some(parent) = protocol_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(protocol_path, include_str!("../../../forge/protocol.md"))?;

    // 4. Patch block-based files
    patch_forge_block(
        path.join(".gitignore"),
        include_str!("../../../forge/templates/gitignore.template"),
    )?;
    patch_forge_block(path.join("GEMINI.md"), include_str!("../../../GEMINI.md"))?;

    // 5. Update gemini settings
    let furnace_exe = crate::test_utils::get_the_furnace_bin();
    if let Some(exe) = furnace_exe {
        let settings_path = path.join(".gemini/settings.json");
        let mut settings: serde_json::Value = if settings_path.exists() {
            let content = std::fs::read_to_string(&settings_path)?;
            serde_json::from_str(&content).unwrap_or_else(|_| serde_json::json!({}))
        } else {
            std::fs::create_dir_all(path.join(".gemini"))?;
            serde_json::json!({})
        };

        // Ensure mcpServers object exists
        if !settings.is_object() {
            settings = serde_json::json!({"mcpServers": {}});
        } else if settings.get("mcpServers").is_none() {
            settings
                .as_object_mut()
                .unwrap()
                .insert("mcpServers".to_string(), serde_json::json!({}));
        }

        // Surgically inject/update only the-furnace
        if let Some(mcp_servers) = settings
            .get_mut("mcpServers")
            .and_then(|v| v.as_object_mut())
        {
            mcp_servers.insert(
                "the-furnace".to_string(),
                serde_json::json!({
                    "command": exe.to_string_lossy(),
                    "args": ["--stdio"]
                }),
            );
        }

        std::fs::write(&settings_path, serde_json::to_string_pretty(&settings)?)?;
    }

    // 6. Update manifest schema if needed (preserving project-specific values)
    patch_manifest(path.join("forge/registry/manifest.json"))?;

    Ok(())
}

fn patch_manifest(path: PathBuf) -> anyhow::Result<()> {
    if !path.exists() {
        return Ok(());
    }

    let mut manifest = registry::read_manifest(&path)?;
    let mut modified = false;

    // Ensure 'stack' field exists in config (Schema Evolution)
    // We don't overwrite if it already has a value, but we ensure the structure is there
    if manifest.config.stack.is_none() {
        manifest.config.stack = Some(registry::TechnologyStack {
            name: "Undefined Stack".to_string(),
            dependencies: Vec::new(),
        });
        modified = true;
    }

    if modified {
        registry::write_manifest(&path, &manifest)?;
    }

    Ok(())
}

fn patch_forge_block(file_path: std::path::PathBuf, new_payload: &str) -> anyhow::Result<()> {
    let begin_marker = "# --- BEGIN FORGE BLOCK ---";
    let end_marker = "# --- END FORGE BLOCK ---";

    let inner_content = extract_block(new_payload, begin_marker, end_marker);
    let payload = if inner_content.is_empty() {
        new_payload.trim()
    } else {
        inner_content.trim()
    };

    let wrapped_block = format!("{}\n{}\n{}", begin_marker, payload, end_marker);

    if !file_path.exists() {
        std::fs::write(file_path, format!("{}\n", wrapped_block))?;
        return Ok(());
    }

    let existing = std::fs::read_to_string(&file_path)?;

    let mut final_content = String::new();
    if let Some(begin_idx) = existing.find(begin_marker) {
        if let Some(end_idx) = existing.find(end_marker) {
            let prefix = existing[..begin_idx].trim_end();
            let suffix = existing[end_idx + end_marker.len()..].trim_start();

            if !prefix.is_empty() {
                final_content.push_str(prefix);
                final_content.push_str("\n\n");
            }
            final_content.push_str(&wrapped_block);
            if !suffix.is_empty() {
                final_content.push_str("\n\n");
                final_content.push_str(suffix);
            }
            final_content.push('\n');
        } else {
            // Found start but no end? Prepend for safety
            let clean_existing = existing.trim_start();
            final_content.push_str(&wrapped_block);
            final_content.push_str("\n\n");
            final_content.push_str(clean_existing);
        }
    } else {
        // No markers found, prepend
        let clean_existing = existing.trim_start();
        final_content.push_str(&wrapped_block);
        if !clean_existing.is_empty() {
            final_content.push_str("\n\n");
            final_content.push_str(clean_existing);
        } else {
            final_content.push('\n');
        }
    }

    std::fs::write(file_path, final_content)?;
    Ok(())
}

fn extract_block<'a>(content: &'a str, begin: &str, end: &str) -> &'a str {
    if let Some(start_idx) = content.find(begin)
        && let Some(end_idx) = content.find(end)
    {
        let block_start = start_idx + begin.len();
        if end_idx > block_start {
            return content[block_start..end_idx].trim();
        }
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{FacilityConfig, Manifest, StackDependency, TechnologyStack};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_check_dependencies_from_manifest() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let forge_reg = path.join("forge/registry");
        fs::create_dir_all(&forge_reg).unwrap();

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "0.1.0".to_string(),
            config: FacilityConfig {
                stack: Some(TechnologyStack {
                    name: "Test Stack".to_string(),
                    dependencies: vec![StackDependency {
                        name: "ls".to_string(),
                        cmd: "ls".to_string(),
                        args: vec!["--version".to_string()],
                    }],
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let content = serde_json::to_string(&manifest).unwrap();
        fs::write(forge_reg.join("manifest.json"), content).unwrap();

        let checks = check_dependencies(path);
        assert!(!checks.is_empty());
        assert_eq!(checks[0].name, "ls");
    }

    #[test]
    fn test_bootstrap_creates_all_agents() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        for (name, _) in AGENTS {
            assert!(temp.path().join("forge/assets/agents").join(name).exists());
        }
    }

    #[test]
    fn test_bootstrap_fail_on_file() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("file.txt");
        std::fs::write(&file_path, "test").unwrap();

        let result = bootstrap(&file_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_evolve_basic() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        bootstrap(path).unwrap();

        // Modify an agent spec to test force update
        let agent_path = path.join("forge/assets/agents/smith.md");
        fs::write(&agent_path, "old content").unwrap();

        evolve(path).unwrap();

        let new_content = fs::read_to_string(&agent_path).unwrap();
        assert_ne!(new_content, "old content");
    }

    #[test]
    fn test_patch_manifest_evolution() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("manifest.json");
        // Manifest WITHOUT stack
        let content = r#"{"project":"T","version":"1","config":{"gates":{}},"specifications":[]}"#;
        std::fs::write(&path, content).unwrap();
        patch_manifest(path.clone()).unwrap();
        let updated = crate::registry::read_manifest(&path).unwrap();
        assert!(updated.config.stack.is_some());
    }

    #[test]
    fn test_patch_forge_block_new_content_no_markers() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("test.txt");
        std::fs::write(&file_path, "existing").unwrap();
        // new_content has no markers
        patch_forge_block(file_path.clone(), "no markers here").unwrap();
        let content = std::fs::read_to_string(&file_path).unwrap();
        let expected =
            "# --- BEGIN FORGE BLOCK ---\nno markers here\n# --- END FORGE BLOCK ---\n\nexisting";
        assert_eq!(content, expected);
    }

    #[test]
    fn test_extract_block_no_markers() {
        assert_eq!(extract_block("no markers", "START", "END"), "");
    }

    #[test]
    fn test_patch_forge_block_start_only() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("test.txt");
        let content = "# --- BEGIN FORGE BLOCK ---\nexisting data";
        std::fs::write(&file_path, content).unwrap();

        let new_content = "# --- BEGIN FORGE BLOCK ---\nnew data\n# --- END FORGE BLOCK ---";
        patch_forge_block(file_path.clone(), new_content).unwrap();

        let patched = std::fs::read_to_string(file_path).unwrap();
        assert!(patched.contains("new data"));
        assert!(patched.contains("# --- END FORGE BLOCK ---"));
    }

    #[test]
    fn test_patch_forge_block_no_markers() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("test.txt");
        let content = "existing data";
        std::fs::write(&file_path, content).unwrap();

        let new_content = "# --- BEGIN FORGE BLOCK ---\nnew data\n# --- END FORGE BLOCK ---";
        patch_forge_block(file_path.clone(), new_content).unwrap();

        let patched = std::fs::read_to_string(file_path).unwrap();
        assert!(patched.contains("new data"));
        assert!(patched.starts_with("# --- BEGIN FORGE BLOCK ---"));
        assert!(patched.contains("existing data"));
    }

    #[test]
    fn test_patch_manifest_no_op() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let manifest_path = path.join("manifest.json");
        let manifest = Manifest {
            project: "Test".to_string(),
            version: "0.1.0".to_string(),
            config: FacilityConfig {
                stack: Some(TechnologyStack::default()),
                ..Default::default()
            },
            ..Default::default()
        };
        std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

        let result = patch_manifest(manifest_path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_check_dependencies_no_stack() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let forge_reg = path.join("forge/registry");
        fs::create_dir_all(&forge_reg).unwrap();

        let manifest = Manifest {
            project: "Test".to_string(),
            version: "0.1.0".to_string(),
            config: FacilityConfig {
                stack: None,
                ..Default::default()
            },
            ..Default::default()
        };
        let content = serde_json::to_string(&manifest).unwrap();
        fs::write(forge_reg.join("manifest.json"), content).unwrap();

        let checks = check_dependencies(path);
        assert!(checks.is_empty());
    }

    #[test]
    fn test_bootstrap_existing_manifest() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let manifest_path = path.join("forge/registry/manifest.json");
        fs::create_dir_all(manifest_path.parent().unwrap()).unwrap();
        fs::write(&manifest_path, "EXISTING").unwrap();
        
        bootstrap(path).unwrap();
        
        assert_eq!(fs::read_to_string(&manifest_path).unwrap(), "EXISTING");
    }

    #[test]
    fn test_patch_manifest_missing() {
        let temp = tempdir().unwrap();
        assert!(patch_manifest(temp.path().join("missing.json")).is_ok());
    }

    #[test]
    fn test_extract_block_reversed_markers() {
        assert_eq!(extract_block("END\ncontent\nSTART", "START", "END"), "");
    }

    #[test]
    fn test_patch_forge_block_empty_file() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("empty.txt");
        patch_forge_block(path.clone(), "payload").unwrap();
        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains("BEGIN FORGE BLOCK"));
    }

    #[test]
    fn test_evolve_invalid_settings_json() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let settings_path = path.join(".gemini/settings.json");
        fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
        fs::write(&settings_path, "INVALID JSON").unwrap();
        
        evolve(path).unwrap();
        
        let content = fs::read_to_string(settings_path).unwrap();
        assert!(content.contains("the-furnace"));
    }
}
