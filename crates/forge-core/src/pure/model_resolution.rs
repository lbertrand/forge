use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaModelConfig {
    pub model: String,
    pub effort: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PersonaMatrix {
    pub assignments: HashMap<String, PersonaModelConfig>,
    pub adversarial_pairing_active: bool,
}

impl PersonaMatrix {
    pub fn get(&self, persona_name: &str) -> Option<&PersonaModelConfig> {
        self.assignments.get(persona_name)
    }

    pub fn read_from_file(runtime_dir: &std::path::Path) -> Option<Self> {
        let path = runtime_dir.join("persona_matrix.json");
        if !path.exists() {
            return None;
        }
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub fn write_to_file(&self, runtime_dir: &std::path::Path) -> std::io::Result<()> {
        if !runtime_dir.exists() {
            std::fs::create_dir_all(runtime_dir)?;
        }
        let path = runtime_dir.join("persona_matrix.json");
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)
    }
}

/// Determines if a given CLI model supports the `--effort` flag.
/// Models such as Claude or GPT variants do not accept `--effort` parameters in `agy`.
pub fn supports_effort(model: Option<&str>) -> bool {
    let Some(m) = model else {
        return true;
    };
    let lower = m.to_lowercase();
    !lower.contains("claude") && !lower.contains("gpt")
}

/// Builds a pure AI classification prompt asking AGY to map available models to personas based on intent.
/// Zero vendor or model name knowledge is hardcoded in Rust source code.
pub fn build_classification_prompt(available_models_output: &str) -> String {
    format!(
        r#"# FORGE PERSONA MODEL RESOLUTION PROTOCOL
Analyze the list of available CLI models below and assign the most appropriate model and reasoning effort level (low|medium|high) for each Forge persona role based on their operational intent.

Available Models Output:
{}

Persona Intents & Operational Requirements:
- smith (Builder): High-volume code generation and TDD refactoring (effort: medium).
- inspector (Behavioral Reviewer): Rigorous verification of behavioral specifications; should use a DIFFERENT provider architecture than smith if multiple vendors are present to guarantee genuine adversarial review (effort: high).
- auditor (Industrial Compliance): Maximum reasoning depth for security, quality gates, and compliance audits (effort: high).
- analyst (Product Vision): Architectural reasoning and product specification decomposition (effort: high).
- planner (Blueprint Contracts): High-precision interface and contract formulation (effort: high).
- foreman (Task Dispatcher): Fast status evaluation and baton passing (effort: medium).
- chief (Final Acceptance): Independent high-reasoning final sign-off (effort: high).
- integrator (Industrial Merge): Clean workspace branch merging, global verification, and archival sweep (effort: medium).

Return ONLY a single valid JSON object in this exact schema with no extra text or markdown formatting:
{{
  "assignments": {{
    "smith": {{ "model": "selected_model_id", "effort": "medium" }},
    "inspector": {{ "model": "selected_model_id", "effort": "high" }},
    "auditor": {{ "model": "selected_model_id", "effort": "high" }},
    "analyst": {{ "model": "selected_model_id", "effort": "high" }},
    "planner": {{ "model": "selected_model_id", "effort": "high" }},
    "foreman": {{ "model": "selected_model_id", "effort": "medium" }},
    "chief": {{ "model": "selected_model_id", "effort": "high" }},
    "integrator": {{ "model": "selected_model_id", "effort": "medium" }}
  }},
  "adversarial_pairing_active": true
}}"#,
        available_models_output.trim()
    )
}

/// Parses the JSON response returned by the AGY AI classification prompt.
pub fn parse_ai_matrix_json(json_str: &str) -> Option<PersonaMatrix> {
    let trimmed = json_str.trim();
    let clean_json = if let Some(stripped) = trimmed.strip_prefix("```json") {
        stripped.strip_suffix("```").unwrap_or(stripped).trim()
    } else if let Some(stripped) = trimmed.strip_prefix("```") {
        stripped.strip_suffix("```").unwrap_or(stripped).trim()
    } else {
        trimmed
    };

    serde_json::from_str::<PersonaMatrix>(clean_json).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_build_classification_prompt() {
        let sample_models = "model-a   Model A (Fast)\nmodel-b   Model B (Pro)";
        let prompt = build_classification_prompt(sample_models);
        assert!(prompt.contains("FORGE PERSONA MODEL RESOLUTION PROTOCOL"));
        assert!(prompt.contains("model-a   Model A (Fast)"));
    }

    #[test]
    fn should_parse_ai_matrix_json() {
        let json_payload = r#"{
  "assignments": {
    "smith": { "model": "model-a", "effort": "medium" },
    "inspector": { "model": "model-b", "effort": "high" }
  },
  "adversarial_pairing_active": true
}"#;
        let matrix = parse_ai_matrix_json(json_payload).expect("Failed to parse JSON");
        assert!(matrix.adversarial_pairing_active);
        assert_eq!(matrix.get("smith").unwrap().model, "model-a");
        assert_eq!(matrix.get("inspector").unwrap().model, "model-b");
    }

    #[test]
    fn should_parse_fenced_markdown_json() {
        let fenced_json = r#"```json
{
  "assignments": {
    "smith": { "model": "model-a", "effort": "low" }
  },
  "adversarial_pairing_active": false
}
```"#;
        let matrix = parse_ai_matrix_json(fenced_json).expect("Failed to parse fenced JSON");
        assert!(!matrix.adversarial_pairing_active);
        assert_eq!(matrix.get("smith").unwrap().model, "model-a");
    }

    #[test]
    fn should_identify_models_that_support_effort() {
        assert!(supports_effort(Some("gemini-3.6-flash-medium")));
        assert!(supports_effort(Some("gemini-3.1-pro-high")));
        assert!(supports_effort(None));

        assert!(!supports_effort(Some("claude-sonnet-4-6")));
        assert!(!supports_effort(Some("claude-opus-4-6-thinking")));
        assert!(!supports_effort(Some("gpt-4o")));
    }
}
