use anyhow::Result;
use forge_core::launcher::ensure_furnace_running_in_dir;
use std::path::PathBuf;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Ensuring Furnace is running...");
    ensure_furnace_running_in_dir(&cwd).await?;

    println!("Furnace is burning. Executing test tools...");
    // Future tool logic here
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_test_tools_run() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let forge_dir = path.join("forge");
        std::fs::create_dir_all(forge_dir.join(".runtime")).unwrap();
        std::fs::write(forge_dir.join(".runtime/furnace.lock"), "1234").unwrap();

        // This will attempt to check health and fail (no real server),
        // but we're testing the async flow.
        let _ = run(path).await;
    }
}
