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
    if let Some(task_id) = forge_core::traceability::extract_task_id(commit_msg)
        && let Ok(task) = provider.get_task(&task_id)
    {
        let blueprint_id = task.blueprint;
        let blueprint_path = cwd.join(format!(
            "forge/registry/blueprints/{}/blueprint.md",
            blueprint_id
        ));

        if blueprint_path.exists() {
            if let Err(e) =
                SpecificationValidator::check_bdd_scenarios(&blueprint_path, cwd)
            {
                return Err(anyhow!("BDD Scenario check failed: {}", e));
            }

            let content = std::fs::read_to_string(&blueprint_path)?;
            if !content.contains("TECHNICAL DESIGN") {
                return Err(anyhow!(
                    "Mandatory TECHNICAL DESIGN section missing in blueprint {}",
                    blueprint_id
                ));
            }
        }
    }

    Ok(warnings)
}
