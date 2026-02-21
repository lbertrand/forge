use serde::{Deserialize, Serialize};
use std::path::Path;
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
    (".gitignore", include_str!("../../../forge/templates/gitignore.template")),
];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StackDependency {
    pub name: String,
    pub cmd: String,
    pub args: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TechnologyStack {
    pub name: String,
    pub dependencies: Vec<StackDependency>,
}

pub fn get_default_stack() -> TechnologyStack {
    TechnologyStack {
        name: "Rust Stack".to_string(),
        dependencies: vec![
            StackDependency {
                name: "rustc".to_string(),
                cmd: "rustc".to_string(),
                args: vec!["--version".to_string()],
            },
            StackDependency {
                name: "cargo".to_string(),
                cmd: "cargo".to_string(),
                args: vec!["--version".to_string()],
            },
            StackDependency {
                name: "git".to_string(),
                cmd: "git".to_string(),
                args: vec!["--version".to_string()],
            },
            StackDependency {
                name: "cargo-tarpaulin".to_string(),
                cmd: "cargo".to_string(),
                args: vec!["tarpaulin".to_string(), "--version".to_string()],
            },
        ],
    }
}

pub struct DependencyCheck {
    pub name: String,
    pub status: bool,
}

pub fn check_dependencies(path: &Path) -> Vec<DependencyCheck> {
    let stack_path = path.join("forge/registry/stack.json");
    let stack = if stack_path.exists() {
        std::fs::read_to_string(stack_path)
            .ok()
            .and_then(|s| serde_json::from_str::<TechnologyStack>(&s).ok())
            .unwrap_or_else(get_default_stack)
    } else {
        get_default_stack()
    };

    stack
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
        .collect()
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
      "static_analysis": "echo 'RE-25: Define static analysis command'",
      "style": "echo 'RE-26: Define style compliance command'",
      "test": "echo 'RE-1: Define test runner command'",
      "coverage": "echo 'RE-4: Define coverage tool command'"
    }
  },
  "specifications": []
}"#,
        )?;
    }

    let stack_path = path.join("forge/registry/stack.json");
    if !stack_path.exists() {
        std::fs::write(
            &stack_path,
            r#"{
  "name": "Undefined Stack",
  "dependencies": []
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
    patch_forge_block(path.join(".gitignore"), include_str!("../../../.gitignore"))?;
    patch_forge_block(
        path.join(".goosehints"),
        include_str!("../../../.goosehints"),
    )?;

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
    if let (Some(start), Some(end)) = (existing.find(begin_marker), existing.find(end_marker)) {
        // Replace existing block
        final_content.push_str(&existing[..start]);
        final_content.push_str(begin_marker);
        final_content.push('\n');
        final_content.push_str(&new_forge_block);
        final_content.push('\n');
        final_content.push_str(&existing[end..]);
    } else {
        // Append Forge block if markers not found
        final_content.push_str(&existing);
        if !existing.ends_with('\n') {
            final_content.push('\n');
        }
        final_content.push_str(begin_marker);
        final_content.push('\n');
        final_content.push_str(&new_forge_block);
        final_content.push('\n');
        final_content.push_str(end_marker);
        final_content.push('\n');
    }

    std::fs::write(file_path, final_content)?;
    Ok(())
}

fn extract_block(content: &str, begin: &str, end: &str) -> String {
    if let (Some(start), Some(stop)) = (content.find(begin), content.find(end)) {
        let block_start = start + begin.len();
        content[block_start..stop].trim().to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_evolve_basic() {
        let temp = tempdir().unwrap();
        let path = temp.path();

        // 1. Manually setup an "old" state
        let recipes_dir = path.join(".goose/recipes");
        std::fs::create_dir_all(&recipes_dir).unwrap();
        std::fs::write(recipes_dir.join("analyst.yaml"), "OLD CONTENT").unwrap();

        let gitignore_path = path.join(".gitignore");
        std::fs::write(&gitignore_path, "USER CONTENT\n# --- BEGIN FORGE BLOCK ---\nOLD FORGE CONTENT\n# --- END FORGE BLOCK ---\nMORE USER CONTENT").unwrap();

        // 2. Evolve
        evolve(path).unwrap();

        // 3. Verify
        let new_analyst = std::fs::read_to_string(recipes_dir.join("analyst.yaml")).unwrap();
        assert_ne!(new_analyst, "OLD CONTENT");
        assert!(new_analyst.contains("Analyst"));

        let new_gitignore = std::fs::read_to_string(&gitignore_path).unwrap();
        assert!(new_gitignore.contains("USER CONTENT"));
        assert!(new_gitignore.contains("MORE USER CONTENT"));
        assert!(new_gitignore.contains("# --- BEGIN FORGE BLOCK ---"));
        assert!(!new_gitignore.contains("OLD FORGE CONTENT"));
        assert!(new_gitignore.contains("forge/workspaces/")); // From new content
    }

    #[test]
    fn test_evolve_no_existing_markers() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let gitignore_path = path.join(".gitignore");
        std::fs::write(&gitignore_path, "USER CONTENT").unwrap();

        evolve(path).unwrap();

        let new_gitignore = std::fs::read_to_string(&gitignore_path).unwrap();
        assert!(new_gitignore.contains("USER CONTENT"));
        assert!(new_gitignore.contains("# --- BEGIN FORGE BLOCK ---"));
        assert!(new_gitignore.contains("forge/workspaces/"));
    }

    #[test]
    fn test_check_dependencies_results_are_consistent() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let results = check_dependencies(path);

        for check in results {
            let (cmd, args) = if check.name == "cargo-tarpaulin" {
                ("cargo", vec!["tarpaulin", "--version"])
            } else {
                (check.name.as_str(), vec!["--version"])
            };

            let expected_status = Command::new(cmd)
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            assert_eq!(
                check.status, expected_status,
                "Status mismatch for {}",
                check.name
            );
        }
    }

    #[test]
    fn test_check_dependencies_includes_all_required() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let results = check_dependencies(path);
        let required = vec!["rustc", "cargo", "git", "cargo-tarpaulin"];
        for dep in required {
            assert!(
                results.iter().any(|c| c.name == dep),
                "Missing check for {}",
                dep
            );
        }
    }

    #[test]
    fn test_check_dependencies_from_stack_json() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        let forge_reg = path.join("forge/registry");
        std::fs::create_dir_all(&forge_reg).unwrap();

        let stack = TechnologyStack {
            name: "Custom Stack".to_string(),
            dependencies: vec![StackDependency {
                name: "test-dep".to_string(),
                cmd: "ls".to_string(),
                args: vec![".".to_string()],
            }],
        };
        let content = serde_json::to_string(&stack).unwrap();
        std::fs::write(forge_reg.join("stack.json"), content).unwrap();

        let results = check_dependencies(path);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "test-dep");
    }

    #[test]
    fn test_bootstrap_creates_all_recipes() {
        let temp_dir = tempdir().unwrap();
        bootstrap(temp_dir.path()).unwrap();

        let recipes = vec![
            "analyst.yaml",
            "auditor.yaml",
            "chief.yaml",
            "foreman.yaml",
            "inspector.yaml",
            "planner.yaml",
            "smith.yaml",
        ];

        for recipe in recipes {
            assert!(
                temp_dir.path().join(".goose/recipes").join(recipe).exists(),
                "Missing recipe: {}",
                recipe
            );
        }
    }

    #[test]
    fn test_bootstrap_creates_core_assets() {
        let temp_dir = tempdir().unwrap();
        bootstrap(temp_dir.path()).unwrap();

        let core_assets = vec!["forge/protocol.md", ".goosehints", ".gitignore"];

        for asset in core_assets {
            let asset_path = temp_dir.path().join(asset);
            assert!(asset_path.exists(), "Missing core asset: {}", asset);

            let content = std::fs::read_to_string(asset_path).unwrap();
            assert!(!content.is_empty(), "Asset {} is empty", asset);

            if asset == ".gitignore" || asset == ".goosehints" {
                assert!(
                    content.contains("# --- BEGIN FORGE BLOCK ---"),
                    "Asset {} is missing BEGIN marker",
                    asset
                );
                assert!(
                    content.contains("# --- END FORGE BLOCK ---"),
                    "Asset {} is missing END marker",
                    asset
                );
            }
        }
    }

    #[test]
    fn test_bootstrap_creates_directories_and_files() {
        let temp_dir = tempdir().unwrap();
        let result = bootstrap(temp_dir.path());
        assert!(result.is_ok());

        assert!(temp_dir.path().join("forge/registry/blueprints").exists());
        assert!(temp_dir.path().join("forge/specifications").exists());
        assert!(temp_dir.path().join(".goose/recipes").exists());
        assert!(
            temp_dir
                .path()
                .join("forge/registry/manifest.json")
                .exists()
        );

        let manifest_content =
            std::fs::read_to_string(temp_dir.path().join("forge/registry/manifest.json")).unwrap();
        assert!(manifest_content.contains("\"project\":"));
        assert!(manifest_content.contains("\"config\":"));
        assert!(manifest_content.contains("\"gates\":"));
    }
}

#[cfg(test)]
mod smith_recipe_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_bootstrap_smith_recipe_compliance() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        let smith_path = temp.path().join(".goose/recipes/smith.yaml");
        let content = std::fs::read_to_string(smith_path).unwrap();

        assert!(
            content.contains("TDD pulse"),
            "Smith recipe must mention TDD pulse"
        );
        assert!(
            content.contains("Red-Green-Refactor"),
            "Smith recipe must mention Red-Green-Refactor"
        );
        assert!(
            content.contains("minimal code"),
            "Smith recipe must mandate minimal code"
        );
        assert!(
            content.contains("prohibited from writing implementation code until a failing test"),
            "Smith recipe must prohibit early implementation"
        );
        assert!(
            content.contains("commit changes at the end of every Green and Refactor phase"),
            "Smith recipe must mandate commits after each pulse phase"
        );
    }
}

#[cfg(test)]
mod coverage_init_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_bootstrap_manifest_already_exists() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        std::fs::create_dir_all(path.join("forge/registry")).unwrap();
        let manifest_path = path.join("forge/registry/manifest.json");
        std::fs::write(&manifest_path, "EXISTING").unwrap();

        bootstrap(path).unwrap();

        let content = std::fs::read_to_string(&manifest_path).unwrap();
        assert_eq!(content, "EXISTING");
    }
}

#[cfg(test)]
mod inspector_auditor_recipe_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_bootstrap_inspector_recipe_compliance() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        let inspector_path = temp.path().join(".goose/recipes/inspector.yaml");
        let content = std::fs::read_to_string(inspector_path).unwrap();

        assert!(
            content.contains("EARS VALIDATION"),
            "Inspector recipe must mention EARS validation"
        );
        assert!(
            content.contains("read_task"),
            "Inspector recipe must use read_task tool"
        );
    }

    #[test]
    fn test_bootstrap_auditor_recipe_compliance() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        let auditor_path = temp.path().join(".goose/recipes/auditor.yaml");
        let content = std::fs::read_to_string(auditor_path).unwrap();

        assert!(
            content.contains("100% COVERAGE VERIFICATION"),
            "Auditor recipe must mention 100% coverage"
        );
        assert!(
            content.contains("coverage_check"),
            "Auditor recipe must use coverage_check tool"
        );
    }

    #[test]
    fn test_bootstrap_chief_recipe_compliance() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        let chief_path = temp.path().join(".goose/recipes/chief.yaml");
        let content = std::fs::read_to_string(chief_path).unwrap();

        assert!(
            content.contains("REVIEW PACKAGE"),
            "Chief recipe must mention Review Package"
        );
        assert!(
            content.contains("HITL GATE"),
            "Chief recipe must mention HITL Gate"
        );
        assert!(
            content.contains("Human-in-the-loop"),
            "Chief recipe must mention Human-in-the-loop"
        );
    }

    #[test]
    fn test_bootstrap_foreman_recipe_compliance() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        let foreman_path = temp.path().join(".goose/recipes/foreman.yaml");
        let content = std::fs::read_to_string(foreman_path).unwrap();

        assert!(
            content.contains("Post-Pulse Reflection"),
            "Foreman recipe must mention Post-Pulse Reflection"
        );
        assert!(
            content.contains("task statuses"),
            "Foreman recipe must mention task statuses"
        );
    }

    #[test]
    fn test_bootstrap_analyst_recipe_compliance() {
        let temp = tempdir().unwrap();
        bootstrap(temp.path()).unwrap();
        let analyst_path = temp.path().join(".goose/recipes/analyst.yaml");
        let content = std::fs::read_to_string(analyst_path).unwrap();

        assert!(
            content.contains("STRATEGIC SYNC"),
            "Analyst recipe must mention Strategic Sync"
        );
        assert!(
            content.contains("Mandate Traceability Matrix"),
            "Analyst recipe must mention Mandate Traceability Matrix"
        );
    }

    #[test]
    fn test_evolve_missing_new_block() {
        let temp = tempdir().unwrap();
        let file_path = temp.path().join("test.txt");
        std::fs::write(
            &file_path,
            "# --- BEGIN FORGE BLOCK ---\nOLD\n# --- END FORGE BLOCK ---\n",
        )
        .unwrap();

        // New content WITHOUT markers
        let new_content = "NO MARKERS HERE";
        patch_forge_block(file_path.clone(), new_content).unwrap();

        // Should NOT change the file
        let content = std::fs::read_to_string(&file_path).unwrap();
        assert!(content.contains("OLD"));
    }

    #[test]
    fn test_extract_block_no_markers() {
        let content = "Just some text without markers";
        let block = extract_block(content, "START", "END");
        assert!(block.is_empty());
    }

    #[test]
    fn test_get_default_stack_returns_rust_stack() {
        let stack = get_default_stack();
        assert_eq!(stack.name, "Rust Stack");
        let deps: Vec<String> = stack.dependencies.iter().map(|d| d.name.clone()).collect();
        assert!(deps.contains(&"rustc".to_string()));
        assert!(deps.contains(&"cargo".to_string()));
        assert!(deps.contains(&"git".to_string()));
        assert!(deps.contains(&"cargo-tarpaulin".to_string()));
    }
}
