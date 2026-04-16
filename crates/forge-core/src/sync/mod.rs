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

        eprintln!(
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
            .map_err(|e| eprintln!("Warning: Failed to prune archives: {}", e))
            .ok();
        }

        let mut global_report = crate::validator::ValidationReport::default();
        let mut sync_count = 0;

        let mut new_manifest = manifest.clone();
        let mut active_spec_ids = Vec::new();

        // 2. Synchronize Specifications and Blueprints
        for spec in &mut new_manifest.specifications {
            // Validates specification design doc
            let _ = self.sync_specification(&spec.id, "DERIVED", &mut global_report)?;

            for blueprint in &mut spec.blueprints {
                let discovered_tasks =
                    self.sync_blueprint(&spec.id, &blueprint.id, &mut global_report)?;

                // Update the task ledger in the manifest
                if blueprint.tasks != discovered_tasks {
                    blueprint.tasks = discovered_tasks;
                    eprintln!(
                        "  {} Updated task ledger for blueprint: {}/{}",
                        style("→").yellow(),
                        spec.id,
                        blueprint.id
                    );
                    sync_count += 1;
                }
            }

            // After blueprints are synced, we can compute the spec status for the production schedule check
            let status = spec.compute_status();
            if status == crate::pure::task_machine::SpecificationStatus::Approved
                || status == crate::pure::task_machine::SpecificationStatus::Implementation
            {
                active_spec_ids.push(spec.id.clone());
            }
        }

        // 3. Prune production_schedule if it exists
        if let Some(schedule) = &mut new_manifest.production_schedule {
            let original_count = schedule.len();
            schedule.retain(|spec_id| active_spec_ids.contains(spec_id));
            if schedule.len() != original_count {
                eprintln!(
                    "  {} Pruned {} inactive specifications from production schedule.",
                    style("→").yellow(),
                    original_count - schedule.len()
                );
                sync_count += 1;
            }
        }

        // 4. Finalize and Commit
        crate::registry::write_manifest(&manifest_path, &new_manifest)?;

        if sync_count > 0 || new_manifest != manifest {
            let actual_sync_count = if sync_count > 0 { sync_count } else { 1 };
            eprintln!(
                "{}",
                style(format!(
                    "✔ Successfully synchronized {} Registry artifacts.",
                    actual_sync_count
                ))
                .green()
            );

            // Automatic commit of Registry changes
            if let Err(e) = self
                .workspace
                .commit_all("chore: synchronize Registry task ledger and schedule")
            {
                eprintln!(
                    "  {} Failed to auto-commit sync changes: {}",
                    style("⚠").red(),
                    e
                );
            } else {
                eprintln!(
                    "  {} Registry changes committed to history.",
                    style("✓").green().dim()
                );
            }
        } else {
            eprintln!("{}", style("✔ Registry is already in sync.").green().dim());
        }

        // 5. Report Compliance warnings
        if !global_report.ears_warnings.is_empty() {
            eprintln!(
                "\n{}",
                style("EARS Syntax Compliance Report:").bold().yellow()
            );
            for warning in &global_report.ears_warnings {
                eprintln!("  - {}", warning);
            }
        }

        if !global_report.is_empty() {
            eprintln!();
        }

        Ok(())
    }
}
