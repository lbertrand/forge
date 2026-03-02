use serde::Deserialize;
use std::path::Path;
use anyhow::{Result, anyhow};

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
    let combined = format!("{}

{}", recipe.prompt, recipe.instructions);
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
        assert!(result.unwrap_err().to_string().contains("Recipe file not found"));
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
        assert!(result.unwrap_err().to_string().contains("Failed to parse recipe"));
    }

    #[test]
    fn test_get_combined_system_message() {
        let recipe = AgentRecipe {
            prompt: "Prompt".to_string(),
            instructions: "Instructions".to_string(),
            ..Default::default()
        };
        let combined = get_combined_system_message(&recipe);
        assert_eq!(combined, "Prompt

Instructions");
    }

    #[test]
    fn test_get_combined_system_message_trim() {
        let recipe = AgentRecipe {
            prompt: "  Prompt  ".to_string(),
            instructions: "  Instructions  ".to_string(),
            ..Default::default()
        };
        let combined = get_combined_system_message(&recipe);
        assert_eq!(combined, "Prompt  

  Instructions");
    }
}
