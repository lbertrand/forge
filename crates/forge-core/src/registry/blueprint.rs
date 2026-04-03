use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct Blueprint {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing)]
    pub tasks: Vec<String>,
}

/// Internal logic to get technical blueprint data (task list, etc)
pub fn get_blueprint_data(
    project_root: &Path,
    specification_id: &str,
    blueprint_id: &str,
) -> Result<Blueprint> {
    let bp_dir = project_root
        .join("forge/registry/specifications")
        .join(specification_id)
        .join("blueprints")
        .join(blueprint_id);

    let mut blueprint = Blueprint {
        id: blueprint_id.to_string(),
        ..Default::default()
    };

    let tasks_dir = bp_dir.join("tasks");
    if tasks_dir.is_dir() {
        let mut tasks = std::collections::HashSet::new();
        for entry in std::fs::read_dir(tasks_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                let ext = path.extension().and_then(|s| s.to_str());
                if (ext == Some("json") || ext == Some("toon"))
                    && let Some(file_stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    tasks.insert(file_stem.to_string());
                }
            }
        }
        let mut sorted_tasks: Vec<String> = tasks.into_iter().collect();
        sorted_tasks.sort();
        blueprint.tasks = sorted_tasks;
    }

    Ok(blueprint)
}

/// Semantic: Read the blueprint design document (Markdown)
pub fn read_blueprint(
    project_root: &Path,
    specification_id: &str,
    blueprint_id: &str,
) -> Result<String> {
    let bp_path = project_root
        .join("forge/registry/specifications")
        .join(specification_id)
        .join("blueprints")
        .join(blueprint_id)
        .join("blueprint.md");
    std::fs::read_to_string(bp_path)
        .map_err(|e| anyhow::anyhow!("Error reading blueprint doc: {}", e))
}

/// Semantic: Write the blueprint design document (Markdown)
pub fn write_blueprint(
    project_root: &Path,
    specification_id: &str,
    blueprint_id: &str,
    content: &str,
) -> Result<()> {
    let bp_dir = project_root
        .join("forge/registry/specifications")
        .join(specification_id)
        .join("blueprints")
        .join(blueprint_id);

    std::fs::create_dir_all(&bp_dir)?;
    let bp_path = bp_dir.join("blueprint.md");
    std::fs::write(bp_path, content)
        .map_err(|e| anyhow::anyhow!("Error writing blueprint doc: {}", e))
}
