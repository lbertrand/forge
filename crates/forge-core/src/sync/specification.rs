use crate::sync::{Inconsistency, SyncTool};
use crate::validator::{SpecificationValidator, ValidationReport};
use anyhow::Result;

impl SyncTool {
    pub fn sync_specification(
        &self,
        specification_id: &str,
        report: &mut ValidationReport,
    ) -> Result<Option<Inconsistency>> {
        let full_path = self.project_root.join(format!(
            "forge/registry/specifications/{}/specification.md",
            specification_id
        ));
        if !full_path.exists() {
            return Ok(Some(Inconsistency::MissingSpecification {
                specification_id: specification_id.to_string(),
            }));
        }

        // Validate using consolidated validator
        match SpecificationValidator::validate_markdown(&full_path, false, &self.project_root) {
            Ok(val_report) => {
                report.append(val_report);
                Ok(None)
            }
            Err(e) => Ok(Some(Inconsistency::CorruptedSpecification {
                specification_id: specification_id.to_string(),
                error: e.to_string(),
            })),
        }
    }
}
