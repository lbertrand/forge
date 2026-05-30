pub mod archival {
    pub use forge_core::industrial::merge::archival::perform_archival_sweep;
}
pub mod sorting {
    pub use forge_core::industrial::merge::sorting::sort_approved_tasks;
}
pub use self::archival::perform_archival_sweep;
pub use self::sorting::sort_approved_tasks;

#[cfg(test)]
mod tests;

use anyhow::Result;
use forge_core::industrial::merge::IndustrialMergeService;
use std::path::PathBuf;

// Re-exports/imports for test compatibility
pub use console::style;
pub use forge_core::audit::AuditLog;
pub use forge_core::pure::merge_engine::SemanticMergeEngine;
pub use forge_core::registry;
pub use forge_core::workspace::WorkspaceManager;
pub use std::collections::HashMap;
pub use std::path::Path;
pub use std::process::Command;

pub fn run(cwd: PathBuf) -> Result<()> {
    let service = IndustrialMergeService::new(cwd);
    service.perform_industrial_merge_all()
}
