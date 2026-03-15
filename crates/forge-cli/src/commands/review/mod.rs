pub mod gates;
pub mod modularity;
pub mod traceability;

use anyhow::{Result, anyhow};
use forge_core::registry::read_manifest;
use std::path::PathBuf;
use self::traceability::check_traceability;
use self::gates::run_gates;
use self::modularity::check_modularity;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Quality Gate Initiated (Chief active)");

    let manifest_path = cwd.join("forge/registry/manifest.json");
    if !manifest_path.exists() {
        return Err(anyhow!("Manifest not found at {:?}", manifest_path));
    }

    let manifest = read_manifest(&manifest_path)?;
    println!("Executing Quality Gates for project: {}", manifest.project);

    // 1. Traceability Check
    check_traceability(&cwd)?;

    // 2. Execute Quality Gates
    run_gates(&cwd, &manifest.config.gates)?;

    // 3. Modularity Compliance Check (RE-33, RE-36)
    check_modularity(&cwd)?;

    println!("All Quality Gates PASSED. Task is ready for Director review.");
    Ok(())
}

#[cfg(test)]
mod tests;
