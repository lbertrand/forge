use anyhow::{anyhow, Result};
use forge_core::registry::read_manifest;
use forge_core::traceability::TraceabilityProvider;
use std::path::PathBuf;
use std::process::Command;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Quality Gate Initiated (Chief active)");

    let manifest_path = cwd.join("forge/registry/manifest.json");
    if !manifest_path.exists() {
        return Err(anyhow!("Manifest not found at {:?}", manifest_path));
    }

    let manifest = read_manifest(&manifest_path)?;
    println!("Executing Quality Gates for project: {}", manifest.project);

    // 1. Traceability Check
    println!("--- Traceability Report ---");
    let provider = TraceabilityProvider::new(&cwd);

    // Get latest commit message
    let output = Command::new("git")
        .arg("-C")
        .arg(&cwd)
        .args(["log", "-1", "--pretty=%B"])
        .output()?;

    let commit_msg = String::from_utf8_lossy(&output.stdout);
    match provider.trace_commit(&commit_msg) {
        Ok(reqs) => {
            println!("Commit traced to Task ID in message.");
            println!("Associated EARS Requirements:");
            for req in reqs {
                println!("  [✓] {}", req);
            }
        }
        Err(e) => {
            println!("Warning: Traceability check incomplete: {}", e);
        }
    }
    println!("---------------------------");

    // 2. Execute Quality Gates
    for (name, command) in &manifest.config.gates {
        println!("Running Gate [{}]: {}", name, command);

        let status = if cfg!(target_os = "windows") {
            Command::new("cmd")
                .arg("/C")
                .arg(command)
                .current_dir(&cwd)
                .status()?
        } else {
            Command::new("sh")
                .arg("-c")
                .arg(command)
                .current_dir(&cwd)
                .status()?
        };

        if !status.success() {
            return Err(anyhow!(
                "Quality Gate [{}] failed with status: {}",
                name,
                status
            ));
        }
        println!("Gate [{}] PASSED", name);
    }

    println!("All Quality Gates PASSED. Task is ready for Director review.");
    Ok(())
}
