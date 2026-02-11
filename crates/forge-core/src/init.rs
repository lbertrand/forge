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
    (".gitignore", include_str!("../../../.gitignore")),
];

pub struct DependencyCheck {
    pub name: String,
    pub status: bool,
}

pub fn check_dependencies() -> Vec<DependencyCheck> {
    let dependencies = vec![
        ("rustc", vec!["--version"]),
        ("cargo", vec!["--version"]),
        ("git", vec!["--version"]),
        ("cargo-tarpaulin", vec!["tarpaulin", "--version"]),
    ];

    dependencies
        .into_iter()
        .map(|(name, args)| {
            let (cmd, actual_args) = if name == "cargo-tarpaulin" {
                ("cargo", args)
            } else {
                (name, args)
            };

            let status = Command::new(cmd)
                .args(actual_args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            DependencyCheck {
                name: name.to_string(),
                status,
            }
        })
        .collect()
}

pub fn bootstrap(path: &std::path::Path) -> anyhow::Result<()> {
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
  "project": "Forge Project",
  "version": "0.1.0",
  "config": {
    "gates": {
      "static_analysis": "echo 'No static analysis command configured'",
      "style": "echo 'No style command configured'",
      "test": "echo 'No test command configured'",
      "coverage": "echo 'No coverage command configured'"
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_dependencies_results_are_consistent() {
        let results = check_dependencies();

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
        let results = check_dependencies();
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
    fn test_bootstrap_creates_all_recipes() {
        let temp_dir = std::env::temp_dir().join("forge_test_recipes");
        if temp_dir.exists() {
            std::fs::remove_dir_all(&temp_dir).unwrap();
        }
        std::fs::create_dir_all(&temp_dir).unwrap();

        bootstrap(&temp_dir).unwrap();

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
                temp_dir.join(".goose/recipes").join(recipe).exists(),
                "Missing recipe: {}",
                recipe
            );
        }

        std::fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn test_bootstrap_creates_core_assets() {
        let temp_dir = std::env::temp_dir().join("forge_test_assets");
        if temp_dir.exists() {
            std::fs::remove_dir_all(&temp_dir).unwrap();
        }
        std::fs::create_dir_all(&temp_dir).unwrap();

        bootstrap(&temp_dir).unwrap();

        let core_assets = vec!["forge/protocol.md", ".goosehints", ".gitignore"];

        for asset in core_assets {
            let asset_path = temp_dir.join(asset);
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

        std::fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn test_bootstrap_creates_directories_and_files() {
        let temp_dir = std::env::temp_dir().join("forge_test_bootstrap");
        if temp_dir.exists() {
            std::fs::remove_dir_all(&temp_dir).unwrap();
        }
        std::fs::create_dir_all(&temp_dir).unwrap();

        let result = bootstrap(&temp_dir);
        assert!(result.is_ok());

        assert!(temp_dir.join("forge/registry/blueprints").exists());
        assert!(temp_dir.join("forge/specifications").exists());
        assert!(temp_dir.join(".goose/recipes").exists());
        assert!(temp_dir.join("forge/registry/manifest.json").exists());

        let manifest_content =
            std::fs::read_to_string(temp_dir.join("forge/registry/manifest.json")).unwrap();
        assert!(manifest_content.contains("\"project\":"));
        assert!(manifest_content.contains("\"config\":"));
        assert!(manifest_content.contains("\"gates\":"));

        // Cleanup
        std::fs::remove_dir_all(&temp_dir).unwrap();
    }
}
