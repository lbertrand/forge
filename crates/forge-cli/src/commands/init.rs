use anyhow::{Result, bail};
use std::path::PathBuf;
use forge_core::init::{DependencyCheck, bootstrap};

pub fn run(
    check_deps: fn() -> Vec<DependencyCheck>,
    cwd: PathBuf
) -> Result<()> {
    println!("Verifying environment...");
    let checks = check_deps();
    let mut all_ok = true;
    for check in checks {
        if check.status {
            println!("  [OK] {}", check.name);
        } else {
            println!("  [FAILED] {}", check.name);
            all_ok = false;
        }
    }

    if !all_ok {
        bail!("Environment verification failed. Please install missing dependencies.");
    }

    println!("Bootstrapping Forge project...");
    bootstrap(&cwd)?;
    println!("Forge project initialized successfully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn mock_check_success() -> Vec<DependencyCheck> {
        vec![
            DependencyCheck { name: "test".to_string(), status: true },
        ]
    }

    fn mock_check_fail() -> Vec<DependencyCheck> {
        vec![
            DependencyCheck { name: "test".to_string(), status: false },
        ]
    }

    #[test]
    fn test_init_success() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let result = run(mock_check_success, path.clone());
        assert!(result.is_ok());
        assert!(path.join("forge/registry/manifest.json").exists());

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
            assert!(path.join(".goose/recipes").join(recipe).exists());
        }

        let core_assets = vec![
            "forge/protocol.md",
            ".goosehints",
            ".gitignore",
        ];
        for asset in core_assets {
            let asset_path = path.join(asset);
            assert!(asset_path.exists());

            if asset == ".gitignore" || asset == ".goosehints" {
                let content = std::fs::read_to_string(asset_path).unwrap();
                assert!(content.contains("# --- BEGIN FORGE BLOCK ---"));
                assert!(content.contains("# --- END FORGE BLOCK ---"));
            }
        }
    }

    #[test]
    fn test_init_fails_on_dependency() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let result = run(mock_check_fail, path);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Environment verification failed. Please install missing dependencies.");
    }
}
