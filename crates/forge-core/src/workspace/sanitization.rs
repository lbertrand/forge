use anyhow::{Result, anyhow};
use std::path::Path;
use std::process::Command;

pub struct Sanitizer;

impl Sanitizer {
    pub fn is_path_sanitary(path: &Path) -> Result<bool> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["status", "--porcelain"])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Git status failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(output.stdout.is_empty())
    }

    pub fn sanitize(path: &Path) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["clean", "-fd"])
            .output()?;

        if !output.status.success() {
            return Err(anyhow!(
                "Git clean failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    }
}
