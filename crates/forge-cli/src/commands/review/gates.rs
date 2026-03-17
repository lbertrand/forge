use anyhow::{Result, anyhow};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use forge_core::registry::GateDefinition;

pub fn run_gates(cwd: &Path, gates: &BTreeMap<String, GateDefinition>) -> Result<()> {
    for (name, gate) in gates {
        if gate.command == "NOT MANDATED" {
            println!("Skipping Gate [{}]: NOT MANDATED", name);
            continue;
        }

        println!("Running Gate [{}]: {}", name, gate.command);

        let status = Command::new("sh")
            .arg("-c")
            .arg(&gate.command)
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
