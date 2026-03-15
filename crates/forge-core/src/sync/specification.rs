use anyhow::{Result, anyhow};
use crate::sync::SyncTool;
use crate::validator::{ValidationReport, SpecificationValidator};
use crate::pure::graph_solver::StatusEngine;

impl SyncTool {
    pub fn sync_specification(
        &self,
        file_path: &str,
        status: &str,
        report: &mut ValidationReport,
    ) -> Result<()> {
        let full_path = self.project_root.join(file_path);
        if !full_path.exists() {
            return Err(anyhow!("Specification file not found: {:?}", full_path));
        }

        // Validate using consolidated validator (Skip S0000)
        if !file_path.contains("S0000_vision.md") {
            let val_report = SpecificationValidator::validate_markdown(
                &full_path,
                false,
                &self.project_root,
            )?;
            report.append(val_report);
        }

        let content = std::fs::read_to_string(&full_path)?;
        let new_content = StatusEngine::patch_markdown_status(&content, status);

        if new_content != content {
            println!(
                "[{}] Status divergence detected. Updating status to '{}'",
                file_path, status
            );
            std::fs::write(&full_path, new_content)?;
        }

        Ok(())
    }
}
