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

fn select_high_effort_model<'a>(models: &[&'a str]) -> Option<&'a str> {
    let high_models: Vec<&'a str> = models
        .iter()
        .copied()
        .filter(|&id| {
            let lower = id.to_lowercase();
            lower.contains("-high") || lower.ends_with("high") || lower.contains("_high")
        })
        .collect();

    if let Some(&m) = high_models
        .iter()
        .find(|id| id.to_lowercase().contains("argon"))
        .or_else(|| {
            high_models
                .iter()
                .find(|id| id.to_lowercase().contains("opus"))
        })
        .or_else(|| {
            high_models
                .iter()
                .find(|id| id.to_lowercase().contains("pro"))
        })
        .or_else(|| {
            high_models
                .iter()
                .find(|id| id.to_lowercase().contains("sonnet"))
        })
        .or_else(|| high_models.first())
    {
        return Some(m);
    }

    if let Some(&m) = models.iter().find(|&id| {
        let lower = id.to_lowercase();
        (lower.contains("argon") || lower.contains("opus") || lower.contains("pro"))
            && !lower.contains("-low")
            && !lower.contains("-medium")
    }) {
        return Some(m);
    }

    if let Some(&m) = models.iter().find(|&id| {
        let lower = id.to_lowercase();
        !lower.contains("-low") && (lower.contains("sonnet") || lower.contains("flash"))
    }) {
        return Some(m);
    }

    models.first().copied()
}

fn select_medium_effort_model<'a>(models: &[&'a str]) -> Option<&'a str> {
    let medium_models: Vec<&'a str> = models
        .iter()
        .copied()
        .filter(|&id| {
            let lower = id.to_lowercase();
            lower.contains("-medium") || lower.ends_with("medium") || lower.contains("_medium")
        })
        .collect();

    if let Some(&m) = medium_models
        .iter()
        .find(|id| id.to_lowercase().contains("flash"))
        .or_else(|| {
            medium_models
                .iter()
                .find(|id| id.to_lowercase().contains("sonnet"))
        })
        .or_else(|| {
            medium_models
                .iter()
                .find(|id| id.to_lowercase().contains("haiku"))
        })
        .or_else(|| medium_models.first())
    {
        return Some(m);
    }

    if let Some(&m) = models.iter().find(|&id| {
        let lower = id.to_lowercase();
        (lower.contains("flash") || lower.contains("haiku"))
            && !lower.contains("-high")
            && !lower.contains("-low")
    }) {
        return Some(m);
    }

    models.first().copied()
}

fn select_low_effort_model<'a>(models: &[&'a str]) -> Option<&'a str> {
    let low_models: Vec<&'a str> = models
        .iter()
        .copied()
        .filter(|&id| {
            let lower = id.to_lowercase();
            lower.contains("-low") || lower.ends_with("low") || lower.contains("_low")
        })
        .collect();

    if let Some(&m) = low_models
        .iter()
        .find(|id| id.to_lowercase().contains("flash"))
        .or_else(|| {
            low_models
                .iter()
                .find(|id| id.to_lowercase().contains("haiku"))
        })
        .or_else(|| {
            low_models
                .iter()
                .find(|id| id.to_lowercase().contains("sonnet"))
        })
        .or_else(|| low_models.first())
    {
        return Some(m);
    }

    select_medium_effort_model(models)
}

#[must_use]
pub fn derive_persona_matrix(
    available_model_ids: &[String],
    quotas: &[super::quota::ModelQuotaInfo],
) -> Option<PersonaMatrix> {
    const DEFAULT_MODELS: &[&str] = &[
        "gemini-3.8-flash-low",
        "gemini-3.8-flash-medium",
        "gemini-3.8-flash-high",
        "claude-sonnet-5-5-high",
        "claude-opus-5-5-high",
        "gpt-oss-120b-medium",
    ];

    let candidates: Vec<&str> = if available_model_ids.is_empty() {
        DEFAULT_MODELS.to_vec()
    } else {
        available_model_ids.iter().map(String::as_str).collect()
    };

    let non_exhausted: Vec<&str> = candidates
        .into_iter()
        .filter(|&id| !is_model_exhausted(id, quotas))
        .collect();

    if non_exhausted.is_empty() {
        return None;
    }

    let gemini_models: Vec<&str> = non_exhausted
        .iter()
        .copied()
        .filter(|&id| id.to_lowercase().contains("gemini"))
        .collect();

    let gemini_medium = select_medium_effort_model(&gemini_models);
    let gemini_low = select_low_effort_model(&gemini_models).or(gemini_medium);
    let gemini_high = select_high_effort_model(&gemini_models).or(gemini_medium);

    let alt_models: Vec<&str> = non_exhausted
        .iter()
        .copied()
        .filter(|&id| {
            let lower = id.to_lowercase();
            lower.contains("claude") || lower.contains("gpt")
        })
        .collect();

    let alt_medium = select_medium_effort_model(&alt_models);
    let alt_low = select_low_effort_model(&alt_models).or(alt_medium);
    let alt_high = select_high_effort_model(&alt_models).or(alt_medium);

    let mut assignments = HashMap::new();
    let adversarial_pairing_active = gemini_medium.is_some() && alt_high.is_some();

    if adversarial_pairing_active {
        let g_medium = gemini_medium.unwrap();
        let g_low = gemini_low.unwrap_or(g_medium);
        let g_high = gemini_high.unwrap_or(g_medium);
        let a_high = alt_high.unwrap();

        assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: g_medium.to_string(),
                effort: "medium".to_string(),
            },
        );
        assignments.insert(
            "inspector".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "auditor".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "chief".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "analyst".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "planner".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "foreman".to_string(),
            PersonaModelConfig {
                model: g_low.to_string(),
                effort: "low".to_string(),
            },
        );
        assignments.insert(
            "integrator".to_string(),
            PersonaModelConfig {
                model: g_low.to_string(),
                effort: "low".to_string(),
            },
        );
    } else if let Some(g_medium) = gemini_medium {
        let g_low = gemini_low.unwrap_or(g_medium);
        let g_high = gemini_high.unwrap_or(g_medium);
        assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: g_medium.to_string(),
                effort: "medium".to_string(),
            },
        );
        assignments.insert(
            "inspector".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "auditor".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "chief".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "analyst".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "planner".to_string(),
            PersonaModelConfig {
                model: g_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "foreman".to_string(),
            PersonaModelConfig {
                model: g_low.to_string(),
                effort: "low".to_string(),
            },
        );
        assignments.insert(
            "integrator".to_string(),
            PersonaModelConfig {
                model: g_low.to_string(),
                effort: "low".to_string(),
            },
        );
    } else {
        let a_high = alt_high?;
        let a_medium = alt_medium.unwrap_or(a_high);
        let a_low = alt_low.unwrap_or(a_medium);
        assignments.insert(
            "smith".to_string(),
            PersonaModelConfig {
                model: a_medium.to_string(),
                effort: "medium".to_string(),
            },
        );
        assignments.insert(
            "inspector".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "auditor".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "chief".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "analyst".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "planner".to_string(),
            PersonaModelConfig {
                model: a_high.to_string(),
                effort: "high".to_string(),
            },
        );
        assignments.insert(
            "foreman".to_string(),
            PersonaModelConfig {
                model: a_low.to_string(),
                effort: "low".to_string(),
            },
        );
        assignments.insert(
            "integrator".to_string(),
            PersonaModelConfig {
                model: a_low.to_string(),
                effort: "low".to_string(),
            },
        );
    }

    Some(PersonaMatrix {
        assignments,
        adversarial_pairing_active,
        catalog_hash: None,
    })
}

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
