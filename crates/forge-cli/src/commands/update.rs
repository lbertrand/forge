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

    // 3. Automatically commit facility updates if inside git repository and files were updated
    if manager.is_inside_work_tree() {
        let committed = manager
            .commit_facility_update("chore(forge): update facility assets and agent definitions")?;
        if committed {
            println!("Facility synchronized and committed changes.");
            return Ok(());
        }
    }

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

        #[tokio::test]
        async fn should_commit_updated_files_when_facility_is_evolved() {
            let temp = tempdir().unwrap();
            let path = temp.path();

            Command::new("git").arg("init").arg(path).output().unwrap();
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

            // Make initial commit
            std::fs::write(path.join("README.md"), "# Test Project").unwrap();
            Command::new("git")
                .arg("-C")
                .arg(path)
                .args(["add", "."])
                .output()
                .unwrap();
            Command::new("git")
                .arg("-C")
                .arg(path)
                .args(["commit", "-m", "initial commit"])
                .output()
                .unwrap();

            // Run update which extracts assets and evolves workspace
            let result = run(path.to_path_buf()).await;
            assert!(result.is_ok());

            // Workspace should be sanitary after automatic commit
            let manager = WorkspaceManager::new(path);
            assert!(manager.is_sanitary().unwrap());

            // Check git log for facility update commit
            let log_output = Command::new("git")
                .arg("-C")
                .arg(path)
                .args(["log", "-1", "--pretty=%s"])
                .output()
                .unwrap();
            let log_str = String::from_utf8_lossy(&log_output.stdout);
            assert!(log_str.contains("chore(forge): update facility assets"));
        }
    }
}
