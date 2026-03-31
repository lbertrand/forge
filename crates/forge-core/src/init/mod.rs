pub mod assets;
pub mod bootstrap;
pub mod evolution;

#[cfg(test)]
mod tests;

use crate::registry;
use std::path::Path;
use std::process::Command;

pub struct DependencyCheck {
    pub name: String,
    pub status: bool,
}

pub fn check_dependencies(path: &Path) -> Vec<DependencyCheck> {
    let manifest_json = path.join("forge/registry/manifest.json");
    let manifest_toon = path.join("forge/registry/manifest.toon");

    let manifest_path = if manifest_toon.exists() {
        Some(manifest_toon)
    } else if manifest_json.exists() {
        Some(manifest_json)
    } else {
        None
    };

    let manifest = if let Some(mp) = manifest_path {
        registry::read_manifest(&mp).ok()
    } else {
        None
    };

    let mut checks = Vec::new();

    if let Some(m) = manifest {
        // 1. Check foundational dependencies from stack
        if let Some(stack) = m.config.stack {
            for dep in stack.dependencies {
                checks.push(perform_check(dep));
            }
        }

        // 2. Check gate dependencies only if gate is mandated
        for (_, gate) in m.config.gates {
            if gate.command != "NOT MANDATED" {
                for dep in gate.dependencies {
                    checks.push(perform_check(dep));
                }
            }
        }
    }

    checks
}

fn perform_check(dep: registry::StackDependency) -> DependencyCheck {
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
}

pub use bootstrap::bootstrap;
pub use evolution::{evolve, extract_block, patch_forge_block, patch_manifest};
