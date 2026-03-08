use anyhow::Result;
use std::path::PathBuf;

pub fn run(_cwd: PathBuf) -> Result<()> {
    println!("Planning Phase Initiated (Planner active)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_plan_run() {
        let temp = tempdir().unwrap();
        let result = run(temp.path().to_path_buf());
        assert!(result.is_ok());
    }
}
