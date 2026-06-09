use crate::registry::read_manifest;
use anyhow::{Result, anyhow};
use std::path::Path;

pub fn read_specification(
    project_root: &Path,
    specification_id: &str,
    global_id: Option<&str>,
) -> Result<String> {
    let manifest_path = project_root.join("forge/registry/manifest.json");
    let manifest = read_manifest(&manifest_path, global_id)?;

    if manifest
        .specifications
        .iter()
        .any(|s| s.id == specification_id)
    {
        let full_path = project_root.join(format!(
            "forge/registry/specifications/{}/specification.md",
            specification_id
        ));
        if full_path.exists() {
            std::fs::read_to_string(&full_path)
                .map_err(|e| anyhow!("Error reading spec file: {}", e))
        } else {
            Err(anyhow!("Specification file not found at {:?}", full_path))
        }
    } else {
        Err(anyhow!(
            "Specification {} not found in manifest",
            specification_id
        ))
    }
}

pub fn write_specification(
    project_root: &Path,
    specification_id: &str,
    content: &str,
) -> Result<()> {
    let spec_dir = project_root
        .join("forge/registry/specifications")
        .join(specification_id);
    std::fs::create_dir_all(&spec_dir)?;
    let spec_path = spec_dir.join("specification.md");
    std::fs::write(spec_path, content).map_err(|e| anyhow!("Error writing spec file: {}", e))
}
