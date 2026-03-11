use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Deserialize, PartialEq, Default, Clone)]
pub struct AgentRecipe {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
pub struct PulseSummary {
    pub verdict: String,
    pub findings: Vec<String>,
    #[serde(default)]
    pub data: Option<serde_json::Value>,
}

pub fn load_recipe(project_root: &Path, recipe_name: &str) -> Result<AgentRecipe> {
    let recipe_path = project_root.join(format!(".goose/recipes/{}.yaml", recipe_name));
    if !recipe_path.exists() {
        return Err(anyhow!("Recipe file not found: {}", recipe_path.display()));
    }

    let content = std::fs::read_to_string(&recipe_path)?;
    let recipe: AgentRecipe = serde_yaml::from_str(&content)
        .map_err(|e| anyhow!("Failed to parse recipe '{}': {}", recipe_name, e))?;

    Ok(recipe)
}

pub fn get_combined_system_message(recipe: &AgentRecipe) -> String {
    let combined = format!(
        "{}

{}",
        recipe.prompt, recipe.instructions
    );
    combined.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_load_recipe_success() {
        let temp = tempdir().unwrap();
        let recipes_dir = temp.path().join(".goose/recipes");
        fs::create_dir_all(&recipes_dir).unwrap();

        let recipe_content = r#"
title: Foreman (Orchestrator)
name: foreman
description: The Manager
prompt: |
  You are the Foreman.
instructions: |
  1. Coordinate
  2. Delegate
"#;
        fs::write(recipes_dir.join("foreman.yaml"), recipe_content).unwrap();

        let recipe = load_recipe(temp.path(), "foreman").unwrap();
        assert_eq!(recipe.title, "Foreman (Orchestrator)");
        assert_eq!(recipe.name, "foreman");
        assert_eq!(recipe.prompt.trim(), "You are the Foreman.");
        assert_eq!(recipe.instructions.trim(), "1. Coordinate\n2. Delegate");
    }

    #[test]
    fn test_load_recipe_missing_file() {
        let temp = tempdir().unwrap();
        let result = load_recipe(temp.path(), "missing");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Recipe file not found")
        );
    }

    #[test]
    fn test_load_recipe_invalid_yaml() {
        let temp = tempdir().unwrap();
        let recipes_dir = temp.path().join(".goose/recipes");
        fs::create_dir_all(&recipes_dir).unwrap();

        let recipe_content = "invalid: yaml: : content";
        fs::write(recipes_dir.join("invalid.yaml"), recipe_content).unwrap();

        let result = load_recipe(temp.path(), "invalid");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Failed to parse recipe")
        );
    }

    #[test]
    #[cfg(unix)]
    fn test_load_recipe_file_read_error() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempdir().unwrap();
        let recipes_dir = temp.path().join(".goose/recipes");
        fs::create_dir_all(&recipes_dir).unwrap();

        let path = recipes_dir.join("noread.yaml");
        fs::write(&path, "test").unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o000);
        fs::set_permissions(&path, perms).unwrap();

        let result = load_recipe(temp.path(), "noread");
        assert!(result.is_err());
        
        // Restore permissions so tempdir cleanup can work
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o644);
        fs::set_permissions(&path, perms).unwrap();
    }

    #[test]
    fn test_get_combined_system_message() {
        let recipe = AgentRecipe {
            prompt: "Prompt".to_string(),
            instructions: "Instructions".to_string(),
            ..Default::default()
        };
        let combined = get_combined_system_message(&recipe);
        assert_eq!(combined, "Prompt\n\nInstructions");
    }

    #[test]
    fn test_get_combined_system_message_trim() {
        let recipe = AgentRecipe {
            prompt: "  Prompt  ".to_string(),
            instructions: "  Instructions  ".to_string(),
            ..Default::default()
        };
        let combined = get_combined_system_message(&recipe);
        assert_eq!(combined, "Prompt  \n\n  Instructions");
    }

    #[test]
    fn test_pulse_summary_serialization() {
        let summary = PulseSummary {
            verdict: "SUCCESS".to_string(),
            findings: vec!["Test".to_string()],
            data: Some(serde_json::json!({"key": "val"})),
        };
        let serialized = serde_json::to_string(&summary).unwrap();
        let deserialized: PulseSummary = serde_json::from_str(&serialized).unwrap();
        assert_eq!(summary, deserialized);
    }
}
