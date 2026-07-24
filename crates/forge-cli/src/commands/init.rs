use anyhow::{Result, anyhow};
use forge_core::init::{DependencyCheck, bootstrap, check_dependencies};
use std::path::{Path, PathBuf};

/// Command struct for initializing a Forge workspace (RE-55)
pub struct InitCommand {
    pub check_deps: fn(&Path) -> Vec<DependencyCheck>,
    pub cwd: PathBuf,
}

impl InitCommand {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            check_deps: check_dependencies,
            cwd,
        }
    }

    pub fn with_deps_check(cwd: PathBuf, check_deps: fn(&Path) -> Vec<DependencyCheck>) -> Self {
        Self { check_deps, cwd }
    }

    pub async fn run(&self) -> Result<()> {
        run(self.check_deps, self.cwd.clone()).await
    }
}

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

    mod when_initializing_workspace {
        use super::*;

        #[tokio::test]
        async fn should_succeed_when_dependencies_are_satisfied() {
            let temp_dir = tempdir().unwrap();
            let path = temp_dir.path().to_path_buf();

            let result = run(mock_check_success, path.clone()).await;
            assert!(result.is_ok());
            assert!(path.join("forge/registry/manifest.json").exists());
            assert!(path.join("forge/assets/agents/analyst.md").exists());
            assert!(path.join("forge/assets/protocol.md").exists());
            assert!(path.join("forge/assets/schemas/manifest.json").exists());
        }

        #[tokio::test]
        async fn should_succeed_via_init_command_struct_in_empty_directory() {
            let temp_dir = tempdir().unwrap();
            let path = temp_dir.path().to_path_buf();

            let cmd = InitCommand::with_deps_check(path.clone(), mock_check_success);
            let result = cmd.run().await;
            assert!(result.is_ok());
            assert!(path.join("forge/registry/manifest.json").exists());
            assert!(path.join("forge/assets/protocol.md").exists());
            assert!(path.join("forge/assets/agents/smith.md").exists());
        }

        #[tokio::test]
        async fn should_bootstrap_offline_standalone_workspace_using_embedded_assets() {
            // BDD Scenario: Offline Bootstrap Logic (RE-55)
            // GIVEN a standalone binary in an empty directory
            // WHEN executing `forge init`
            // THEN the `forge/` directory structure, including `protocol.md` and `assets/`,
            // SHALL be correctly populated from internal binary data.
            let temp_dir = tempdir().unwrap();
            let path = temp_dir.path().to_path_buf();

            let cmd = InitCommand::with_deps_check(path.clone(), mock_check_success);
            let result = cmd.run().await;
            assert!(result.is_ok());

            // Verify registry structure
            assert!(path.join("forge/registry/manifest.json").exists());
            assert!(path.join("forge/registry/specifications").is_dir());

            // Verify embedded core assets populated
            assert!(path.join("forge/assets/protocol.md").exists());
            assert!(path.join("forge/assets/facility.md").exists());
            assert!(path.join("forge/assets/agents/analyst.md").exists());
            assert!(path.join("forge/assets/agents/smith.md").exists());
            assert!(path.join("forge/assets/agents/foreman.md").exists());
            assert!(path.join("forge/assets/schemas/manifest.json").exists());
            assert!(
                path.join("forge/assets/templates/vision.md.template")
                    .exists()
            );
        }

        #[tokio::test]
        async fn should_fail_when_dependencies_are_missing() {
            let temp_dir = tempdir().unwrap();
            let path = temp_dir.path().to_path_buf();

            fn mock_check_fail(_: &Path) -> Vec<DependencyCheck> {
                vec![DependencyCheck {
                    name: "test".to_string(),
                    status: false,
                }]
            }

            let result = run(mock_check_fail, path).await;
            let err = result.unwrap_err();
            assert!(err.to_string().contains("Environment verification failed"));
        }
    }
}
