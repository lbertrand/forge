use anyhow::{Result, anyhow};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

pub fn run_gates(cwd: &Path, gates: &BTreeMap<String, String>) -> Result<()> {
    for (name, command) in gates {
        println!("Running Gate [{}]: {}", name, command);

        let status = Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(cwd)
            .status()?;

        if !status.success() {
            return Err(anyhow!(
                "Quality Gate [{}] failed with status: {}",
                name,
                status
            ));
        }
        println!("Gate [{}] PASSED", name);
    }
    Ok(())
}
