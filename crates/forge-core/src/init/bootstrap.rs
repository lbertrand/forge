use crate::init::assets::{AGENTS, CORE_ASSETS, TEMPLATES};
use anyhow::Result;
use std::path::Path;

pub fn bootstrap(path: &Path) -> Result<()> {
    let dirs = vec![
        "forge/registry/specifications",
        "forge/assets/agents",
        "forge/templates",
        ".gemini",
    ];

    for dir in dirs {
        std::fs::create_dir_all(path.join(dir))?;
    }

    // Add furnace as a persistent MCP server in settings.json
    let furnace_exe = crate::test_utils::get_the_furnace_bin();
    if let Some(exe) = furnace_exe {
        let settings = serde_json::json!({
            "mcpServers": {
                "the-furnace": {
                    "command": exe.to_string_lossy(),
                    "args": ["--stdio"]
                }
            }
        });
        std::fs::write(
            path.join(".gemini/settings.json"),
            serde_json::to_string_pretty(&settings)?,
        )?;
    }

    let manifest_json = path.join("forge/registry/manifest.json");
    let manifest_toon = path.join("forge/registry/manifest.toon");

    if !manifest_json.exists() && !manifest_toon.exists() {
        std::fs::write(
            &manifest_json,
            r#"{
  "project": "New Forge Project",
  "version": "0.1.0",
  "vision": {
    "status": "DRAFT"
  },
  "config": {
    "gates": {
      "coverage": { "command": "NOT MANDATED", "threshold": 95.0, "dependencies": [] },
      "formal_verification": { "command": "NOT MANDATED", "dependencies": [] },
      "mutation_testing": { "command": "NOT MANDATED", "dependencies": [] },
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
    "stack": {
      "name": "Undefined Stack",
      "dependencies": []
    }
  },
  "specifications": []
}"#,
        )?;
    }

    for (name, content) in AGENTS {
        let agent_path = path.join("forge/assets/agents").join(name);
        if !agent_path.exists() {
            std::fs::write(agent_path, content)?;
        }
    }

    for (name, content) in CORE_ASSETS {
        let asset_path = path.join(name);
        if let Some(parent) = asset_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if !asset_path.exists() {
            std::fs::write(asset_path, content)?;
        }
    }

    for (name, content) in TEMPLATES {
        let template_path = path.join(name);
        if let Some(parent) = template_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if !template_path.exists() {
            std::fs::write(template_path, content)?;
        }
    }

    Ok(())
}
