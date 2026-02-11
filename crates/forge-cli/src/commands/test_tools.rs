use anyhow::Result;
use forge_core::launcher::ensure_furnace_running_in_dir;
use std::path::PathBuf;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Ensuring Furnace is running...");
    ensure_furnace_running_in_dir(&cwd)?;
    println!("Furnace is ready. Executing tool command.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_test_tools_run() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().to_path_buf();
        let forge_dir = path.join("forge");
        fs::create_dir_all(&forge_dir).unwrap();
        fs::write(forge_dir.join("furnace.lock"), "1234").unwrap();

        let result = run(path);
        assert!(result.is_ok());
    }
}
