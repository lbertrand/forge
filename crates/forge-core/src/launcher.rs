use std::path::Path;

pub fn verify_furnace_running_in_dir(dir: &Path) -> bool {
    dir.join("forge/furnace.lock").exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::fs;

    #[test]
    fn test_verify_furnace_running_no_lock() {
        let temp_dir = tempdir().unwrap();
        assert!(!verify_furnace_running_in_dir(temp_dir.path()));
    }

    #[test]
    fn test_verify_furnace_running_with_lock() {
        let temp_dir = tempdir().unwrap();
        let forge_dir = temp_dir.path().join("forge");
        fs::create_dir_all(&forge_dir).unwrap();
        fs::write(forge_dir.join("furnace.lock"), "1234").unwrap();
        
        assert!(verify_furnace_running_in_dir(temp_dir.path()));
    }
}