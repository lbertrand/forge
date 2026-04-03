use crate::sync::SyncTool;
use crate::validator::{SpecificationValidator, ValidationReport};
use anyhow::{Result, anyhow};

impl SyncTool {
    pub fn sync_specification(
        &self,
        specification_id: &str,
        _status: &str,
        report: &mut ValidationReport,
    ) -> Result<bool> {
        let full_path = self.project_root.join(format!(
            "forge/registry/specifications/{}/specification.md",
            specification_id
        ));
        if !full_path.exists() {
            return Err(anyhow!("Specification file not found: {:?}", full_path));
        }

        // Validate using consolidated validator
        let val_report =
            SpecificationValidator::validate_markdown(&full_path, false, &self.project_root)?;
        report.append(val_report);

        // We no longer patch the status line in Markdown as it's now a derived view.
        Ok(false)
    }
}
