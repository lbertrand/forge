use super::quota::{is_model_exhausted, parse_usage_output};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaModelConfig {
    pub model: String,
    #[serde(default)]
    pub effort: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PersonaMatrix {
    pub assignments: HashMap<String, PersonaModelConfig>,
    #[serde(default)]
    pub adversarial_pairing_active: bool,
    #[serde(default)]
    pub catalog_hash: Option<String>,
}

pub const MANDATORY_PERSONAS: &[&str] = &[
    "smith",
    "inspector",
    "auditor",
    "analyst",
    "planner",
    "foreman",
    "chief",
    "integrator",
];

#[must_use]
pub fn has_all_mandatory_personas(matrix: &PersonaMatrix) -> bool {
    MANDATORY_PERSONAS
        .iter()
        .all(|persona_name| matrix.assignments.contains_key(*persona_name))
}

#[must_use]
pub fn parse_available_model_ids(models_output: &str) -> Vec<String> {
    models_output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with("Fetching")
                || trimmed.starts_with("Available")
                || trimmed.starts_with('#')
            {
                None
            } else {
                trimmed
                    .split_whitespace()
                    .next()
                    .map(|model_id_str| model_id_str.trim().to_string())
            }
        })
        .collect()
}

#[must_use]
pub fn compute_catalog_hash(model_ids: &[String]) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut sorted = model_ids.to_vec();
    sorted.sort();
    let mut hasher = DefaultHasher::new();
    sorted.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

impl PersonaMatrix {
    #[must_use]
    pub fn get(&self, persona_name: &str) -> Option<&PersonaModelConfig> {
        self.assignments.get(persona_name)
    }

    #[must_use]
    pub fn read_from_file(runtime_dir: &std::path::Path) -> Option<Self> {
        let path = runtime_dir.join("persona_matrix.json");
        crate::fs_utils::read_json_file(&path)
    }

    pub fn write_to_file(&self, runtime_dir: &std::path::Path) -> std::io::Result<()> {
        let path = runtime_dir.join("persona_matrix.json");
        crate::fs_utils::write_json_file(&path, self)
    }
}

#[must_use]
pub fn supports_effort(model: Option<&str>) -> bool {
    let Some(model_name) = model else {
        return true;
    };
    let lower = model_name.to_lowercase();
    !lower.contains("claude") && !lower.contains("gpt")
}

#[must_use]
pub fn matrix_has_exhausted_models(matrix: &PersonaMatrix, usage_output: &str) -> bool {
    let usage_list = parse_usage_output(usage_output);
    if usage_list.is_empty() {
        return false;
    }
    matrix
        .assignments
        .values()
        .any(|model_config| is_model_exhausted(&model_config.model, &usage_list))
}

#[must_use]
pub fn is_matrix_stale(matrix: &PersonaMatrix, usage_output: &str) -> bool {
    if !has_all_mandatory_personas(matrix) {
        return true;
    }

    let usage_list = parse_usage_output(usage_output);
    if usage_list.is_empty() {
        return false;
    }

    if matrix
        .assignments
        .values()
        .any(|model_config| is_model_exhausted(&model_config.model, &usage_list))
    {
        return true;
    }

    if !matrix.adversarial_pairing_active {
        let mut category_available: HashMap<&str, bool> = HashMap::new();
        for quota_info in &usage_list {
            let entry = category_available
                .entry(&quota_info.category)
                .or_insert(true);
            if quota_info.is_exhausted {
                *entry = false;
            }
        }
        let available_categories_count =
            category_available.values().filter(|&&avail| avail).count();
        if available_categories_count >= 2 {
            return true;
        }
    }

    false
}

#[must_use]
pub fn is_matrix_stale_against_catalog(
    matrix: &PersonaMatrix,
    available_model_ids: &[String],
) -> bool {
    if available_model_ids.is_empty() {
        return false;
    }

    if matrix.assignments.values().any(|model_config| {
        !available_model_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&model_config.model))
    }) {
        return true;
    }

    if let Some(ref saved_hash) = matrix.catalog_hash {
        let current_hash = compute_catalog_hash(available_model_ids);
        if saved_hash != &current_hash {
            return true;
        }
    }

    false
}

#[must_use]
pub fn build_classification_prompt(
    available_models_output: &str,
    usage_output: Option<&str>,
) -> String {
    let usage_section = if let Some(usage) =
        usage_output.filter(|setting| !setting.trim().is_empty())
    {
        let parsed = parse_usage_output(usage);
        let exhausted: Vec<_> = parsed
            .iter()
            .filter(|quota_info| quota_info.is_exhausted)
            .map(|quota_info| format!("- {} ({})", quota_info.category, quota_info.limit_type))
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
CRITICAL: DO NOT CALL ANY TOOLS. DO NOT READ FILES, RUN COMMANDS, OR SEARCH THE WORKSPACE. ALL INFORMATION NEEDED IS CONTAINED IN THIS PROMPT. IMMEDIATELY RETURN ONLY THE JSON OBJECT.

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

#[must_use]
pub fn parse_ai_matrix_json(json_str: &str) -> Option<PersonaMatrix> {
    let trimmed = json_str.trim();
    if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(trimmed) {
        return Some(matrix);
    }

    if let Some(start) = trimmed.find("```json") {
        let content = &trimmed[start + 7..];
        if let Some(end) = content.rfind("```") {
            let candidate = content[..end].trim();
            if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(candidate) {
                return Some(matrix);
            }
        }
    } else if let Some(start) = trimmed.find("```") {
        let content = &trimmed[start + 3..];
        if let Some(end) = content.rfind("```") {
            let candidate = content[..end].trim();
            if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(candidate) {
                return Some(matrix);
            }
        }
    }

    if let Some((start, end)) = trimmed
        .find('{')
        .zip(trimmed.rfind('}'))
        .filter(|&(start, end)| start < end)
    {
        let candidate = &trimmed[start..=end];
        if let Ok(matrix) = serde_json::from_str::<PersonaMatrix>(candidate) {
            return Some(matrix);
        }
    }

    None
}
