pub mod blueprint;
pub mod specification;

#[cfg(test)]
mod tests;

use crate::registry::read_manifest;
use crate::workspace::WorkspaceManager;
use anyhow::Result;
use console::style;
use std::path::{Path, PathBuf};

pub struct SyncTool {
    pub(crate) project_root: PathBuf,
    workspace: WorkspaceManager,
}

impl SyncTool {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        let root = project_root.as_ref().to_path_buf();
        Self {
            project_root: root.clone(),
            workspace: WorkspaceManager::new(root),
        }
    }

    pub fn sync(&self) -> Result<()> {
        // Ensure the workspace is clean before synchronizing to avoid accidental commits
        if self.workspace.is_inside_work_tree() && !self.workspace.is_sanitary()? {
            anyhow::bail!(
                "{} Workspace is not clean. Please commit or stash changes before syncing.",
                style("⚠").red()
            );
        }

        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;

        println!(
            "{}",
            style("Initiating Facility Synchronization...")
                .bold()
                .cyan()
        );

        // 1. Prune archives if retention policy is defined
        if let Some(retention) = &manifest.config.retention {
            crate::audit::AuditLog::prune_archives(
                &self.project_root.join("forge"),
                retention.archive_retention_days,
            )
            .map_err(|e| println!("Warning: Failed to prune archives: {}", e))
            .ok();
        }

        let mut global_report = crate::validator::ValidationReport::default();
        let mut active_spec_ids = Vec::new();
        let mut sync_count = 0;

        // 2. Synchronize Specifications and Blueprints
        let mut updated_manifest_specs = Vec::new();

        for spec in &manifest.specifications {
            let status = spec.compute_status(&self.project_root)?;

            // Only APPROVED and IMPLEMENTATION specs are eligible for the production schedule
            if status == crate::pure::task_machine::BlueprintStatus::Approved
                || status == crate::pure::task_machine::BlueprintStatus::Implementation
            {
                active_spec_ids.push(spec.id.clone());
            }

            // Validates design docs, but doesn't patch status lines anymore
            if self.sync_specification(
                spec.file.as_str(),
                &status.to_string(),
                &mut global_report,
            )? {
                println!(
                    "  {} Updated specification: {}",
                    style("→").yellow(),
                    spec.id
                );
                sync_count += 1;
            }

            let mut updated_spec = spec.clone();

            // Single Truth Logic:
            // - If spec has a blueprint, status is derived (None in manifest)
            // - If no blueprint, manifest keeps the status (for PROPOSED/APPROVED vision)
            if spec.blueprint.is_some() {
                updated_spec.status = None;
            } else {
                updated_spec.status = Some(status);
            }
            updated_manifest_specs.push(updated_spec);

            if let Some(blueprint_id) = &spec.blueprint {
                if self.sync_blueprint(blueprint_id, &status.to_string(), &mut global_report)? {
                    println!(
                        "  {} Updated blueprint task list: {}",
                        style("→").yellow(),
                        blueprint_id
                    );
                    sync_count += 1;
                }

                // Write back blueprint manifest to store administrative lock if needed
                let blueprint_dir = self
                    .project_root
                    .join("forge/registry/blueprints")
                    .join(blueprint_id);
                let blueprint_path = blueprint_dir.join("manifest.json");
                let toon_path = blueprint_dir.join("manifest.toon");
                
                if blueprint_path.exists() || toon_path.exists() {
                    let mut blueprint = crate::registry::read_blueprint(&blueprint_path)?;
                    // Only store administrative locks in blueprint manifest
                    if status == crate::pure::task_machine::BlueprintStatus::Draft
                        || status == crate::pure::task_machine::BlueprintStatus::Proposed
                        || status == crate::pure::task_machine::BlueprintStatus::Deprecated
                    {
                        blueprint.status = Some(status);
                    } else {
                        blueprint.status = None; // Derived at runtime
                    }

                    crate::registry::write_blueprint(&blueprint_path, &blueprint)?;
                }
            }
        }

        let mut manifest = manifest;
        manifest.specifications = updated_manifest_specs;

        // 3. Prune production_schedule if it exists
        if let Some(schedule) = &mut manifest.production_schedule {
            let original_count = schedule.len();
            schedule.retain(|spec_id| active_spec_ids.contains(spec_id));
            if schedule.len() != original_count {
                println!(
                    "  {} Pruned {} inactive specifications from production schedule.",
                    style("→").yellow(),
                    original_count - schedule.len()
                );
                sync_count += 1;
            }
        }

        // 4. Finalize and Commit
        crate::registry::write_manifest(&manifest_path, &manifest)?;

        if sync_count > 0 {
            println!(
                "{}",
                style(format!(
                    "✔ Successfully synchronized {} Registry artifacts.",
                    sync_count
                ))
                .green()
            );

            // Automatic commit of Registry changes
            if let Err(e) = self
                .workspace
                .commit_all("chore: synchronize Registry statuses and schedule")
            {
                println!(
                    "  {} Failed to auto-commit sync changes: {}",
                    style("⚠").red(),
                    e
                );
            } else {
                println!(
                    "  {} Registry changes committed to history.",
                    style("✓").green().dim()
                );
            }
        } else {
            println!("{}", style("✔ Registry is already in sync.").green().dim());
        }

        // 5. Report Compliance warnings
        if !global_report.ears_warnings.is_empty() {
            println!(
                "\n{}",
                style("EARS Syntax Compliance Report:").bold().yellow()
            );
            for warning in &global_report.ears_warnings {
                println!("  - {}", warning);
            }
        }

        if !global_report.bdd_warnings.is_empty() {
            println!(
                "\n{}",
                style("BDD Scenario Compliance Report:").bold().yellow()
            );
            for warning in &global_report.bdd_warnings {
                println!("  - {}", warning);
            }
        }

        if !global_report.is_empty() {
            println!();
        }

        Ok(())
    }
}
