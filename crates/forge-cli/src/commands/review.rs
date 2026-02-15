use anyhow::{anyhow, Result};
use std::path::PathBuf;
use std::process::Command;
use forge_core::registry::read_manifest;

pub fn run(cwd: PathBuf) -> Result<()> {
    println!("Quality Gate Initiated (Chief active)");
    
    let manifest_path = cwd.join("forge/registry/manifest.json");
    if !manifest_path.exists() {
        return Err(anyhow!("Manifest not found at {:?}", manifest_path));
    }
    
    let manifest = read_manifest(&manifest_path)?;
    
    println!("Executing Quality Gates for project: {}", manifest.project);
    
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
            return Err(anyhow!("Quality Gate [{}] failed with status: {}", name, status));
        }
        println!("Gate [{}] PASSED", name);
    }
    
    println!("All Quality Gates PASSED. Task is ready for Director review.");
    Ok(())
}
