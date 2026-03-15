use anyhow::{Result, anyhow};
use std::path::Path;
use std::process::Command;
use forge_core::traceability::TraceabilityProvider;
use forge_core::validator::SpecificationValidator;

pub fn check_traceability(cwd: &Path) -> Result<()> {
    println!("--- Traceability & Spec Compliance Report ---");
    let provider = TraceabilityProvider::new(cwd);

    // Get latest commit message
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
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

            // Identify Blueprint and Check BDD/Design Compliance
            if let Some(task_id) = forge_core::traceability::extract_task_id(&commit_msg)
                && let Ok(task) = provider.get_task(&task_id)
            {
                let blueprint_id = task.blueprint;
                let blueprint_path = cwd.join(format!(
                    "forge/registry/blueprints/{}/blueprint.md",
                    blueprint_id
                ));

                if blueprint_path.exists() {
                    print!("Checking BDD Scenarios (RE-31)... ");
                    match SpecificationValidator::check_bdd_scenarios(
                        &blueprint_path,
                        cwd,
                    ) {
                        Ok(_) => println!("\x1b[32mPASSED\x1b[0m"),
                        Err(e) => {
                            println!("\x1b[31mFAILED\x1b[0m");
                            return Err(anyhow!("BDD Scenario check failed: {}", e));
                        }
                    }

                    print!("Checking Technical Design (RE-33)... ");
                    let content = std::fs::read_to_string(&blueprint_path)?;
                    if content.contains("TECHNICAL DESIGN") {
                        println!("\x1b[32mPASSED\x1b[0m");
                    } else {
                        println!("\x1b[31mFAILED\x1b[0m");
                        return Err(anyhow!(
                            "Mandatory TECHNICAL DESIGN section missing in blueprint {}",
                            blueprint_id
                        ));
                    }
                }
            }
        }
        Err(e) => {
            println!("Warning: Traceability check incomplete: {}", e);
        }
    }
    println!("---------------------------------------------");
    Ok(())
}
