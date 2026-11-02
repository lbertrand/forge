use super::*;
use forge_core::pure::task_machine::{
    BlueprintStatus, PulsePhase, SpecificationStatus, TaskStatus,
};
use forge_core::registry::{BlueprintEntry, Manifest, SpecificationEntry, manifest::TaskEntry};
use tempfile::tempdir;

pub(crate) fn write_test_manifest(root: &std::path::Path, manifest: &Manifest) {
    let registry_dir = root.join("forge/registry");
    std::fs::create_dir_all(&registry_dir).unwrap();
    let json = serde_json::to_string_pretty(manifest).unwrap();
    std::fs::write(registry_dir.join("manifest.json"), json).unwrap();
}

mod level1_tests;
mod level2_tests;
mod level3_tests;
mod render_tests;
