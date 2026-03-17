use crate::sync::SyncTool;
use crate::validator::{SpecificationValidator, ValidationReport};
use anyhow::{Result, anyhow};

impl SyncTool {
    pub fn sync_specification(
        &self,
        file_path: &str,
        _status: &str,
        report: &mut ValidationReport,
    ) -> Result<bool> {
        let full_path = self.project_root.join(file_path);
        if !full_path.exists() {
            return Err(anyhow!("Specification file not found: {:?}", full_path));
        }

        // Validate using consolidated validator (Skip S0000)
        if !file_path.contains("S0000_vision.md") {
            let val_report =
                SpecificationValidator::validate_markdown(&full_path, false, &self.project_root)?;
            report.append(val_report);
        }

        // We no longer patch the status line in Markdown as it's now a derived view.
        Ok(false)
    }
}
