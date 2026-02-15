use anyhow::{Result, anyhow};
use forge_core::init::evolve;
use forge_core::workspace::WorkspaceManager;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Initiating Facility Evolution...");

    // 1. Safety Check: Prohibit updates if workspace has uncommitted changes
    let manager = WorkspaceManager::new(&cwd);
    if !manager.is_sanitary()? {
        return Err(anyhow!(
            "Cannot update facility: Workspace has uncommitted changes. Please commit or stash your work first."
        ));
    }

    // 2. Perform Evolution
    evolve(&cwd)?;

    println!(
        "Facility Evolution complete. Core recipes and shared protocols have been synchronized."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_update_fails_if_not_sanitary() {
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
}

#[cfg(test)]
mod additional_tests {
    use super::*;
    use std::process::Command;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_update_success() {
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

        std::fs::write(path.join("file.txt"), "content").unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .arg("add")
            .arg(".")
            .output()
            .unwrap();
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["commit", "-m", "init"])
            .output()
            .unwrap();

        let result = run(path.to_path_buf()).await;
        assert!(result.is_ok());
    }
}
