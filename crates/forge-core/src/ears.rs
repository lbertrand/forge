use anyhow::{Result, anyhow};

pub fn validate_ears_syntax(text: &str) -> Result<()> {
    // Strip markdown formatting characters from the start/end of keywords
    let cleaned = text.replace("**", "").replace("*", "").replace("_", "");
    let lower = cleaned.to_lowercase();

    if lower.starts_with("ubiquitous:")
        || lower.starts_with("event-driven:")
        || lower.starts_with("state-driven:")
        || lower.starts_with("optional:")
    {
        if lower.contains("the system shall") {
            return Ok(());
        }
    }
    Err(anyhow!(
        "Invalid EARS syntax: {}. Requirements must start with 'Ubiquitous:', 'Event-driven:', 'State-driven:', or 'Optional:' and contain 'the system shall'.",
        text
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_ubiquitous() {
        assert!(validate_ears_syntax("Ubiquitous: The system shall work.").is_ok());
    }

    #[test]
    fn test_validate_event_driven() {
        assert!(validate_ears_syntax("Event-driven: When trigger, the system shall work.").is_ok());
    }

    #[test]
    fn test_validate_state_driven() {
        assert!(validate_ears_syntax("State-driven: While active, the system shall work.").is_ok());
    }

    #[test]
    fn test_validate_optional() {
        assert!(validate_ears_syntax("Optional: Where included, the system shall work.").is_ok());
    }

    #[test]
    fn test_validate_invalid() {
        assert!(validate_ears_syntax("The system should work.").is_err());
        assert!(validate_ears_syntax("Ubiquitous: The system will work.").is_err());
    }

    #[test]
    fn test_validate_case_insensitive() {
        assert!(validate_ears_syntax("ubiquitous: the system shall work.").is_ok());
    }

    #[test]
    fn test_validate_markdown_bold() {
        assert!(validate_ears_syntax("**Ubiquitous:** The system shall support bolding.").is_ok());
    }

    #[test]
    fn test_validate_markdown_italic() {
        assert!(
            validate_ears_syntax("*Event-driven:* When trigger, the system shall work.").is_ok()
        );
        assert!(
            validate_ears_syntax("_State-driven:_ While active, the system shall work.").is_ok()
        );
    }
}
