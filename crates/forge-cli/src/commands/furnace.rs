use anyhow::Result;
use std::path::PathBuf;
use std::fs;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Starting The Furnace...");
    let forge_dir = cwd.join("forge");
    if !forge_dir.exists() {
        fs::create_dir_all(&forge_dir)?;
    }
    let lock_file = forge_dir.join("furnace.lock");
    fs::write(lock_file, std::process::id().to_string())?;
    
    // In a real implementation, this would start the MCP server
    // and block until terminated, then cleanup the lock file.
    println!("The Furnace is burning.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_furnace_run() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let result = run(path.clone());
        assert!(result.is_ok());
        assert!(path.join("forge/furnace.lock").exists());
    }
}
