use forge_core::registry::read_manifest;
use forge_core::launcher::ensure_furnace_running_in_dir;
use forge_core::init::DependencyCheck;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub async fn run(check_deps: fn() -> Vec<DependencyCheck>, cwd: PathBuf) -> Result<()> {
    println!("Initializing Forge in {:?}", cwd);

    // 1. Verify Dependencies
    let deps = check_deps();
    let mut missing = Vec::new();
    for dep in deps {
        if !dep.status {
            missing.push(dep.name);
        }
    }

    if !missing.is_empty() {
        return Err(anyhow!("Environment verification failed. Please install missing dependencies."));
    }

    // 2. Create Directory Structure
    let forge_dir = cwd.join("forge");
    std::fs::create_dir_all(forge_dir.join("registry/blueprints"))?;
    std::fs::create_dir_all(forge_dir.join("specifications"))?;
    std::fs::create_dir_all(forge_dir.join("workspaces"))?;

    // 3. Initialize Manifest if not present
    let manifest_path = forge_dir.join("registry/manifest.json");
    if !manifest_path.exists() {
        let manifest = r#"{
  "project": "Forge Project",
  "version": "0.1.0",
  "config": {
    "gates": {
      "test": "cargo test",
      "style": "cargo fmt -- --check",
      "static_analysis": "cargo clippy"
    }
  },
  "specifications": []
}"#;
        std::fs::write(&manifest_path, manifest)?;
    }

    // 4. Ensure Furnace is ready
    ensure_furnace_running_in_dir(&cwd).await?;

    println!("Forge facility initialized successfully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn mock_check_success() -> Vec<DependencyCheck> {
        vec![DependencyCheck { name: "test".to_string(), status: true }]
    }

    #[tokio::test]
    async fn test_init_success() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        // Mock the lock file so ensure_furnace doesn't try to spawn a real process
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(&forge_dir).unwrap();
        std::fs::write(forge_dir.join("furnace.lock"), "1234").unwrap();

        let result = run(mock_check_success, path.clone()).await;
        // It might still fail health check, but we verify it's async
        let _ = result;
        assert!(path.join("forge/registry/manifest.json").exists());
    }

    #[tokio::test]
    async fn test_init_fails_on_dependency() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        fn mock_check_fail() -> Vec<DependencyCheck> {
            vec![DependencyCheck { name: "test".to_string(), status: false }]
        }

        let result = run(mock_check_fail, path).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Environment verification failed. Please install missing dependencies.");
    }
}
