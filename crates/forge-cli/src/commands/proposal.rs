use anyhow::{Result, anyhow};
use forge_core::registry::{self, Proposal, ProposalStatus};
use std::path::PathBuf;
use crate::ProposalSubcommand;

pub fn run(cwd: PathBuf, cmd: &ProposalSubcommand) -> Result<()> {
    match cmd {
        ProposalSubcommand::Create { name } => create(cwd, name),
        ProposalSubcommand::Status => status(cwd),
    }
}

fn create(cwd: PathBuf, name: &str) -> Result<()> {
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let mut manifest = registry::read_manifest(&manifest_path)?;

    // Generate ID: P<count+1>
    let id = format!("P{:04}", manifest.proposals.len() + 1);
    let safe_name = name.to_lowercase().replace(' ', "_");
    let prop_dir_name = format!("{}_{}", id, safe_name);
    let prop_dir = cwd.join("forge/proposals").join(&prop_dir_name);

    if prop_dir.exists() {
        return Err(anyhow!("Proposal directory already exists: {:?}", prop_dir));
    }

    std::fs::create_dir_all(&prop_dir)?;

    let proposal_file = prop_dir.join("proposal.md");
    let spec_delta_file = prop_dir.join("spec_delta.md");
    let design_file = prop_dir.join("design.md");

    std::fs::write(&proposal_file, format!("# {}: {}\n\n## 1. STATEMENT OF INTENT\n", id, name))?;
    std::fs::write(&spec_delta_file, format!("# SPEC DELTA: {} ({})\n", id, name))?;
    std::fs::write(&design_file, format!("# DESIGN: {} ({})\n", id, name))?;

    let proposal = Proposal {
        id: id.clone(),
        title: name.to_string(),
        file: format!("forge/proposals/{}/proposal.md", prop_dir_name),
        status: ProposalStatus::Proposed,
        spec_delta: format!("forge/proposals/{}/spec_delta.md", prop_dir_name),
        design: format!("forge/proposals/{}/design.md", prop_dir_name),
    };

    manifest.proposals.push(proposal);
    registry::write_manifest(&manifest_path, &manifest)?;

    println!("Created new proposal {} in {:?}", id, prop_dir);
    Ok(())
}

fn status(cwd: PathBuf) -> Result<()> {
    let manifest_path = cwd.join("forge/registry/manifest.json");
    let manifest = registry::read_manifest(&manifest_path)?;

    if manifest.proposals.is_empty() {
        println!("No proposals found.");
        return Ok(());
    }

    println!("{:<8} {:<40} {:<15}", "ID", "TITLE", "STATUS");
    println!("{}", "-".repeat(63));

    for prop in &manifest.proposals {
        println!("{:<8} {:<40} {:<15}", prop.id, prop.title, prop.status.to_string());
    }

    Ok(())
}
