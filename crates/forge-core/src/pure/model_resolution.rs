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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelQuotaInfo {
    pub category: String,
    pub limit_type: String,
    pub percentage_remaining: Option<u8>,
    pub is_exhausted: bool,
    pub reset_time: Option<String>,
}

/// Parses the tab-separated output returned by `agy --print "/usage"`.
pub fn parse_usage_output(output: &str) -> Vec<ModelQuotaInfo> {
    let mut results = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() >= 3 {
            let category = parts[0].trim().to_string();
            let limit_type = parts[1].trim().to_string();
            let val_str = parts[2].trim();
            let reset_time = parts
                .get(3)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let (percentage_remaining, is_exhausted) = if val_str == "0%" {
                (Some(0), true)
            } else if val_str.ends_with('%') {
                if let Ok(pct) = val_str.trim_end_matches('%').parse::<u8>() {
                    (Some(pct), pct == 0)
                } else {
                    (None, false)
                }
            } else if val_str.to_lowercase() == "disabled" || val_str.to_lowercase() == "exhausted" {
                (Some(0), true)
            } else {
                (None, false)
            };

            results.push(ModelQuotaInfo {
                category,
                limit_type,
                percentage_remaining,
                is_exhausted,
                reset_time,
            });
        }
    }
    results
}

/// Determines if a specific model ID falls into a quota-exhausted category based on parse_usage_output.
pub fn is_model_exhausted(model_id: &str, usage_list: &[ModelQuotaInfo]) -> bool {
    let lower_id = model_id.to_lowercase();
    for quota in usage_list {
        if !quota.is_exhausted {
            continue;
        }
        let lower_cat = quota.category.to_lowercase();
        if lower_cat.contains("claude") || lower_cat.contains("gpt") {
            if lower_id.contains("claude") || lower_id.contains("gpt") {
                return true;
            }
        } else if lower_cat.contains("gemini") {
            if lower_id.contains("gemini") {
                return true;
            }
        }
    }
    false
}

/// Checks if a PersonaMatrix contains any model that is currently exhausted based on parse_usage_output.
pub fn matrix_has_exhausted_models(matrix: &PersonaMatrix, usage_output: &str) -> bool {
    let usage_list = parse_usage_output(usage_output);
    if usage_list.is_empty() {
        return false;
    }
    matrix
        .assignments
        .values()
        .any(|cfg| is_model_exhausted(&cfg.model, &usage_list))
}

/// Sanitizes a PersonaMatrix against real-time usage output.
/// If any persona is assigned to a quota-exhausted model, it is automatically re-mapped
/// to a healthy model with active quota. Returns true if any assignments were modified.
pub fn sanitize_matrix_against_quota(matrix: &mut PersonaMatrix, usage_output: &str) -> bool {
    let usage_list = parse_usage_output(usage_output);
    if usage_list.is_empty() {
        return false;
    }

    // Find a healthy backup model from the existing assignments
    let healthy_model = matrix
        .assignments
        .values()
        .find(|cfg| !is_model_exhausted(&cfg.model, &usage_list))
        .map(|cfg| cfg.model.clone());

    let Some(backup_model) = healthy_model else {
        return false;
    };

    let mut modified = false;
    for (_persona, cfg) in matrix.assignments.iter_mut() {
        if is_model_exhausted(&cfg.model, &usage_list) {
            cfg.model = backup_model.clone();
            modified = true;
        }
    }

    modified
}

/// Builds a pure AI classification prompt asking AGY to map available models to personas based on intent.
/// Zero vendor or model name knowledge is hardcoded in Rust source code.
pub fn build_classification_prompt(
    available_models_output: &str,
    usage_output: Option<&str>,
) -> String {
    let usage_section = if let Some(usage) = usage_output.filter(|s| !s.trim().is_empty()) {
        let parsed = parse_usage_output(usage);
        let exhausted: Vec<_> = parsed
            .iter()
            .filter(|q| q.is_exhausted)
            .map(|q| format!("- {} ({})", q.category, q.limit_type))
            .collect();

        if !exhausted.is_empty() {
            format!(
                "\n\nReal-time Model Quota Warning:\nThe following provider/model categories are currently EXHAUSTED (0% quota remaining):\n{}\nDO NOT assign models from these exhausted categories.",
                exhausted.join("\n")
            )
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    format!(
        r#"# FORGE PERSONA MODEL RESOLUTION PROTOCOL
Analyze the list of available CLI models below and assign the most appropriate model and reasoning effort level (low|medium|high) for each Forge persona role based on their operational intent.

Available Models Output:
{}{}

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
        available_models_output.trim(),
        usage_section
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
        let prompt = build_classification_prompt(sample_models, None);
        assert!(prompt.contains("FORGE PERSONA MODEL RESOLUTION PROTOCOL"));
        assert!(prompt.contains("model-a   Model A (Fast)"));
    }

    #[test]
    fn should_parse_usage_output() {
        let sample_usage = "Gemini Models\tWeekly Limit Remaining\t51%\t2026-08-18T20:37:06Z\nClaude and GPT models\tWeekly Limit Remaining\t0%\t2026-08-18T22:43:50Z";
        let parsed = parse_usage_output(sample_usage);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].category, "Gemini Models");
        assert_eq!(parsed[0].percentage_remaining, Some(51));
        assert!(!parsed[0].is_exhausted);

        assert_eq!(parsed[1].category, "Claude and GPT models");
        assert_eq!(parsed[1].percentage_remaining, Some(0));
        assert!(parsed[1].is_exhausted);

        let prompt = build_classification_prompt("model-a", Some(sample_usage));
        assert!(prompt.contains("Claude and GPT models"));
        assert!(prompt.contains("EXHAUSTED"));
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
