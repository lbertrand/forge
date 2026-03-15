pub mod assets;
pub mod bootstrap;
pub mod evolution;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::Command;
use crate::registry;

pub struct DependencyCheck {
    pub name: String,
    pub status: bool,
}

pub fn check_dependencies(path: &Path) -> Vec<DependencyCheck> {
    let manifest_path = path.join("forge/registry/manifest.json");
    let manifest = if manifest_path.exists() {
        registry::read_manifest(&manifest_path).ok()
    } else {
        None
    };

    if let Some(m) = manifest
        && let Some(stack) = m.config.stack
    {
        return stack
            .dependencies
            .into_iter()
            .map(|dep| {
                let status = Command::new(dep.cmd)
                    .args(dep.args)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);

                DependencyCheck {
                    name: dep.name,
                    status,
                }
            })
            .collect();
    }

    Vec::new() // No stack defined yet, nothing to check
}

pub use bootstrap::bootstrap;
pub use evolution::{evolve, patch_forge_block, patch_manifest, extract_block};
