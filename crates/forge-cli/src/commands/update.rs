use anyhow::{Result, anyhow};
use forge_core::init::evolve;
use forge_core::workspace::WorkspaceManager;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    // 1. Safety Check: Prohibit updates if workspace has uncommitted changes
    let manager = WorkspaceManager::new(&cwd);
    if !manager.is_sanitary()? {
        return Err(anyhow!(
            "Cannot update facility: Workspace has uncommitted changes. Please commit or stash your work first."
        ));
    }

    // 2. Perform Evolution
    evolve(&cwd)?;

    println!("Facility synchronized.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::tempdir;

    mod when_updating_facility {
        use super::*;

        #[tokio::test]
        async fn should_fail_if_workspace_has_uncommitted_changes() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            // Init git repo
            Command::new("git").arg("init").arg(path).output().unwrap();

            // Create untracked file
            std::fs::write(path.join("untracked.txt"), "hello").unwrap();

            let result = run(path.to_path_buf()).await;
            assert!(result.is_err());
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("uncommitted changes")
            );
        }

        #[tokio::test]
        async fn should_succeed_if_workspace_is_sanitary() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            Command::new("git").arg("init").arg(path).output().unwrap();
            // Set name/email for commit to succeed
            Command::new("git")
                .arg("-C")
                .arg(path)
                .args(["config", "user.email", "test@example.com"])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(path)
                .args(["config", "user.name", "test"])
                .output()
                .unwrap();

            let result = run(path.to_path_buf()).await;
            if let Err(e) = &result {
                println!("Update failed: {:?}", e);
            }
            assert!(result.is_ok());
        }
    }
}
