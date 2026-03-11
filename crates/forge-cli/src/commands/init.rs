use anyhow::{Result, anyhow};
use forge_core::init::{DependencyCheck, bootstrap};
use forge_core::launcher::ensure_furnace_running_in_dir;
use std::path::{Path, PathBuf};

pub async fn run(check_deps: fn(&Path) -> Vec<DependencyCheck>, cwd: PathBuf) -> Result<()> {
    println!("Initializing Forge in {:?}", cwd);

    // 1. Verify Dependencies
    let deps = check_deps(&cwd);
    let mut missing = Vec::new();
    for dep in deps {
        if !dep.status {
            missing.push(dep.name);
        }
    }

    if !missing.is_empty() {
        return Err(anyhow!(
            "Environment verification failed. Please install missing dependencies: {}",
            missing.join(", ")
        ));
    }

    // 2. Bootstrap Facility (Source of Truth)
    bootstrap(&cwd)?;

    // 3. Ensure Furnace is ready
    ensure_furnace_running_in_dir(&cwd).await?;

    println!("Forge facility initialized successfully.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn mock_check_success(_: &Path) -> Vec<DependencyCheck> {
        vec![DependencyCheck {
            name: "test".to_string(),
            status: true,
        }]
    }

    #[tokio::test]
    async fn test_init_success() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        // Mock the lock file so ensure_furnace doesn't try to spawn a real process
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        let result = run(mock_check_success, path.clone()).await;
        assert!(result.is_ok());
        assert!(path.join("forge/registry/manifest.json").exists());
        assert!(path.join("forge/assets/agents/analyst.md").exists());
    }

    #[tokio::test]
    async fn test_init_fails_on_dependency() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();

        fn mock_check_fail(_: &Path) -> Vec<DependencyCheck> {
            vec![DependencyCheck {
                name: "test".to_string(),
                status: false,
            }]
        }

        let result = run(mock_check_fail, path).await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Environment verification failed")
        );
    }
}
