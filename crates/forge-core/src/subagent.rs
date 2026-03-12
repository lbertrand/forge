use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, PartialEq, Default, Clone)]
pub struct AgentSpec {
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

pub fn get_combined_system_message(spec: &AgentSpec) -> String {
    let combined = format!(
        "{}

{}",
        spec.prompt, spec.instructions
    );
    combined.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_combined_system_message() {
        let spec = AgentSpec {
            prompt: "Prompt".to_string(),
            instructions: "Instructions".to_string(),
            ..Default::default()
        };
        let combined = get_combined_system_message(&spec);
        assert_eq!(combined, "Prompt\n\nInstructions");
    }

    #[test]
    fn test_get_combined_system_message_trim() {
        let spec = AgentSpec {
            prompt: "  Prompt  ".to_string(),
            instructions: "  Instructions  ".to_string(),
            ..Default::default()
        };
        let combined = get_combined_system_message(&spec);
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
