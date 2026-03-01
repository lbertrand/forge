use crate::registry::{self};
use std::path::{Path, PathBuf};
use std::process::Command;

const RECIPES: &[(&str, &str)] = &[
    (
        "analyst.yaml",
        include_str!("../../../.goose/recipes/analyst.yaml"),
    ),
    (
        "auditor.yaml",
        include_str!("../../../.goose/recipes/auditor.yaml"),
    ),
    (
        "chief.yaml",
        include_str!("../../../.goose/recipes/chief.yaml"),
    ),
    (
        "foreman.yaml",
        include_str!("../../../.goose/recipes/foreman.yaml"),
    ),
    (
        "inspector.yaml",
        include_str!("../../../.goose/recipes/inspector.yaml"),
    ),
    (
        "planner.yaml",
        include_str!("../../../.goose/recipes/planner.yaml"),
    ),
    (
        "smith.yaml",
        include_str!("../../../.goose/recipes/smith.yaml"),
    ),
];

const CORE_ASSETS: &[(&str, &str)] = &[
    (
        "forge/protocol.md",
        include_str!("../../../forge/protocol.md"),
    ),
    (".goosehints", include_str!("../../../.goosehints")),
    (
        ".gitignore",
        include_str!("../../../forge/templates/gitignore.template"),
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
        ".goose/recipes",
    ];

    for dir in dirs {
        std::fs::create_dir_all(path.join(dir))?;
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
      "coverage": "echo 'RE-4: Define coverage tool command'",
      "formal_verification": "echo 'RE-29: Define formal verification command'",
      "mutation_testing": "echo 'RE-4: Define mutation testing command'",
      "static_analysis": "echo 'RE-25: Define static analysis command'",
      "style": "echo 'RE-26: Define style compliance command'",
      "test": "echo 'RE-1: Define test runner command'"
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

    for (name, content) in RECIPES {
        let recipe_path = path.join(".goose/recipes").join(name);
        if !recipe_path.exists() {
            std::fs::write(recipe_path, content)?;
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

    Ok(())
}

/// Facility Evolution: Synchronize existing projects with latest facility assets
pub fn evolve(path: &Path) -> anyhow::Result<()> {
    // 1. Force update recipes
    let recipe_dir = path.join(".goose/recipes");
    std::fs::create_dir_all(&recipe_dir)?;
    for (name, content) in RECIPES {
        std::fs::write(recipe_dir.join(name), content)?;
    }

    // 2. Force update protocol
    let protocol_path = path.join("forge/protocol.md");
    if let Some(parent) = protocol_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(protocol_path, include_str!("../../../forge/protocol.md"))?;

    // 3. Patch block-based files
    patch_forge_block(
        path.join(".gitignore"),
        include_str!("../../../forge/templates/gitignore.template"),
    )?;
    patch_forge_block(
        path.join(".goosehints"),
        include_str!("../../../.goosehints"),
    )?;

    // 4. Update manifest schema if needed (preserving project-specific values)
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

fn patch_forge_block(file_path: std::path::PathBuf, new_content: &str) -> anyhow::Result<()> {
    if !file_path.exists() {
        std::fs::write(file_path, new_content)?;
        return Ok(());
    }

    let existing = std::fs::read_to_string(&file_path)?;
    let begin_marker = "# --- BEGIN FORGE BLOCK ---";
    let end_marker = "# --- END FORGE BLOCK ---";

    // Extract Forge block from new content
    let new_forge_block = extract_block(new_content, begin_marker, end_marker);
    if new_forge_block.is_empty() {
        // If new content doesn't have markers, we can't safely patch
        return Ok(());
    }

    let mut final_content = String::new();
    if let Some(begin_idx) = existing.find(begin_marker) {
        if let Some(end_idx) = existing.find(end_marker) {
            // Replace existing block
            final_content.push_str(&existing[..begin_idx]);
            final_content.push_str(begin_marker);
            final_content.push('\n');
            final_content.push_str(new_forge_block);
            final_content.push('\n');
            final_content.push_str(end_marker);
            final_content.push_str(&existing[end_idx + end_marker.len()..]);
        } else {
            // Found start but no end? Append new block at start position for safety
            final_content.push_str(&existing[..begin_idx]);
            final_content.push_str(begin_marker);
            final_content.push('\n');
            final_content.push_str(new_forge_block);
            final_content.push('\n');
            final_content.push_str(end_marker);
            final_content.push('\n');
            final_content.push_str(&existing[begin_idx..]);
        }
    } else {
        // No markers found, prepend new block
        final_content.push_str(begin_marker);
        final_content.push('\n');
        final_content.push_str(new_forge_block);
        final_content.push('\n');
        final_content.push_str(end_marker);
        final_content.push('\n');
        final_content.push('\n');
        final_content.push_str(&existing);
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
    fn test_bootstrap_creates_all_recipes() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        for (name, _) in RECIPES {
            assert!(temp.path().join(".goose/recipes").join(name).exists());
        }
    }

    #[test]
    fn test_evolve_basic() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        bootstrap(path).unwrap();

        // Modify a recipe to test force update
        let recipe_path = path.join(".goose/recipes/smith.yaml");
        fs::write(&recipe_path, "old content").unwrap();

        evolve(path).unwrap();

        let new_content = fs::read_to_string(&recipe_path).unwrap();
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
        assert_eq!(content, "existing"); // Should return early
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
}
