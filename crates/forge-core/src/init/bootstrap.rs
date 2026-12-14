use crate::assets::AssetExtractor;
use crate::init::evolution::evolve;
use anyhow::Result;
use std::path::Path;

pub fn bootstrap(path: &Path) -> Result<()> {
    let dirs = vec![
        "forge/registry/specifications",
        "forge/assets/agents",
        "forge/assets/templates",
        "forge/assets/schemas",
        ".agents",
    ];

    for dir in dirs {
        std::fs::create_dir_all(path.join(dir))?;
    }

    // 1. Extract all embedded binary assets into target workspace (RE-55)
    AssetExtractor::extract_all(path)?;

    let manifest_json = path.join("forge/registry/manifest.json");

    if !manifest_json.exists() {
        std::fs::write(
            &manifest_json,
            r#"{
  "project": "New Forge Project",
  "version": "1.0.0",
  "vision": {
    "status": "DRAFT"
  },
  "config": {
    "gates": {
      "coverage": { "command": "NOT MANDATED", "threshold": 95.0, "dependencies": [] },
      "formal_verification": { "command": "NOT MANDATED", "dependencies": [] },
      "mutation_testing": { "command": "NOT MANDATED", "dependencies": [] },
      "risk_analysis": { "command": "NOT MANDATED", "dependencies": [] },
      "static_analysis": { "command": "NOT MANDATED", "dependencies": [] },
      "style": { "command": "NOT MANDATED", "dependencies": [] },
      "test": { "command": "NOT MANDATED", "dependencies": [] }
    },
    "modularity": {
      "max_file_lines": 500
    },
    "purity": {
      "pure_directories": [],
      "forbidden_patterns": [],
      "extensions": []
    },
    "retention": {
      "archive_retention_days": 30
    },
    "stack": {
      "name": "Undefined Stack",
      "dependencies": []
    }
  },
  "specifications": []
}"#,
        )?;
    }

    // Delegate all standard file creation/updates (Agents, Protocol, Templates, Blocks) to evolve
    evolve(path)?;

    Ok(())
}
