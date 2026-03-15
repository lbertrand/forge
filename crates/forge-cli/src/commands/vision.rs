use anyhow::Result;
use std::path::PathBuf;
use forge_core::launcher::ensure_furnace_running_in_dir;

pub async fn run(cwd: PathBuf) -> Result<()> {
    println!("Vision Phase Initiated (Analyst active)");
    ensure_furnace_running_in_dir(&cwd).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::fs;

    #[tokio::test]
    async fn test_vision_run() {
        let temp = tempdir().unwrap();
        let path = temp.path();
        
        // Create furnace lock to satisfy auto-launch
        fs::create_dir_all(path.join("forge/.runtime")).unwrap();
        fs::write(path.join("forge/.runtime/furnace.lock"), "1234").unwrap();

        let result = run(path.to_path_buf()).await;
        assert!(result.is_ok());
    }
}
