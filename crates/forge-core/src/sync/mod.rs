pub mod blueprint;
pub mod specification;

#[cfg(test)]
mod tests;

use crate::registry::read_manifest;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub struct SyncTool {
    pub(crate) project_root: PathBuf,
}

impl SyncTool {
    pub fn new<P: AsRef<Path>>(project_root: P) -> Self {
        Self {
            project_root: project_root.as_ref().to_path_buf(),
        }
    }

    pub fn sync(&self) -> Result<()> {
        let manifest_path = self.project_root.join("forge/registry/manifest.json");
        let manifest = read_manifest(&manifest_path)?;

        // Prune archives if retention policy is defined
        if let Some(retention) = &manifest.config.retention {
            crate::audit::AuditLog::prune_archives(
                &self.project_root.join("forge"),
                retention.archive_retention_days,
            )
            .map_err(|e| println!("Warning: Failed to prune archives: {}", e))
            .ok();
        }

        let mut global_report = crate::validator::ValidationReport::default();

        for spec in &manifest.specifications {
            let status = spec.compute_status(&self.project_root)?;
            self.sync_specification(spec.file.as_str(), &status.to_string(), &mut global_report)?;
            if let Some(blueprint_id) = &spec.blueprint {
                self.sync_blueprint(blueprint_id, &status.to_string(), &mut global_report)?;

                // Write back blueprint manifest to eliminate redundant fields
                let blueprint_path = self
                    .project_root
                    .join("forge/registry/blueprints")
                    .join(blueprint_id)
                    .join("manifest.json");
                if blueprint_path.exists() {
                    let blueprint = crate::registry::read_blueprint(&blueprint_path)?;
                    crate::registry::write_blueprint(&blueprint_path, &blueprint)?;
                }
            }
        }

        // Write back main manifest to eliminate redundant fields
        crate::registry::write_manifest(&manifest_path, &manifest)?;

        // Report Compliance warnings
        if !global_report.ears_warnings.is_empty() {
            println!("\nEARS Syntax Compliance Report:");
            for warning in &global_report.ears_warnings {
                println!("  - {}", warning);
            }
        }

        if !global_report.bdd_warnings.is_empty() {
            println!("\nBDD Scenario Compliance Report:");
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
