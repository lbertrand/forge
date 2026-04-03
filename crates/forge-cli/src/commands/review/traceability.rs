use anyhow::{Result, anyhow};
use forge_core::traceability::TraceabilityProvider;
use forge_core::validator::SpecificationValidator;
use std::path::Path;
use std::process::Command;

pub fn check_traceability(cwd: &Path) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    let provider = TraceabilityProvider::new(cwd);

    // Get latest commit message
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["log", "-1", "--pretty=%B"])
        .output()?;

    let commit_msg = String::from_utf8_lossy(&output.stdout);
    match process_traceability(&provider, &commit_msg, cwd) {
        Ok(w) => warnings.extend(w),
        Err(e) => {
            warnings.push(format!("Traceability check incomplete: {}", e));
        }
    }
    Ok(warnings)
}

pub fn process_traceability(
    provider: &TraceabilityProvider,
    commit_msg: &str,
    cwd: &Path,
) -> Result<Vec<String>> {
    let warnings = Vec::new();

    provider.trace_commit(commit_msg)?;

    // Identify Blueprint and Check BDD/Design Compliance
    if let Some(global_id) = forge_core::traceability::extract_global_id(commit_msg) {
        let parts: Vec<&str> = global_id.split('-').collect();
        if parts.len() < 3 {
            return Err(anyhow!("Invalid Global Task ID in commit: {}", global_id));
        }
        let (spec_id, bp_id) = (parts[0], parts[1]);

        let blueprint_path = cwd.join(format!(
            "forge/registry/specifications/{}/blueprints/{}/blueprint.md",
            spec_id, bp_id
        ));

        if blueprint_path.exists() {
            if let Err(e) = SpecificationValidator::check_bdd_scenarios(&blueprint_path, cwd) {
                return Err(anyhow!("BDD Scenario check failed: {}", e));
            }

            let content = std::fs::read_to_string(&blueprint_path)?;
            if !content.contains("TECHNICAL DESIGN") {
                return Err(anyhow!(
                    "Mandatory TECHNICAL DESIGN section missing in blueprint {}",
                    bp_id
                ));
            }
        }
    }

    Ok(warnings)
}
