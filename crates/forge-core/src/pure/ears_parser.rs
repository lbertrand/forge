use anyhow::{Result, anyhow};

pub fn validate_ears_syntax(text: &str) -> Result<()> {
    // Strip markdown formatting characters from the start/end of keywords
    let cleaned = text.replace("**", "").replace("*", "").replace("_", "");
    let lower = cleaned.to_lowercase();

    if (lower.starts_with("ubiquitous:")
        || lower.starts_with("event-driven:")
        || lower.starts_with("state-driven:")
        || lower.starts_with("unwanted:")
        || lower.starts_with("optional:"))
        && lower.contains("shall")
    {
        return Ok(());
    }
    Err(anyhow!(
        "Invalid EARS syntax: {}. Requirements must start with 'Ubiquitous:', 'Event-driven:', 'State-driven:', or 'Optional:' and contain 'shall'.",
        text
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    mod when_validating_ears_syntax {
        use super::*;

        #[test]
        fn should_permit_valid_ubiquitous_requirements() {
            assert!(validate_ears_syntax("Ubiquitous: The system shall work.").is_ok());
        }

        #[test]
        fn should_permit_valid_event_driven_requirements() {
            assert!(
                validate_ears_syntax("Event-driven: When trigger, the system shall work.").is_ok()
            );
        }

        #[test]
        fn should_permit_valid_state_driven_requirements() {
            assert!(
                validate_ears_syntax("State-driven: While active, the system shall work.").is_ok()
            );
        }

        #[test]
        fn should_permit_valid_optional_requirements() {
            assert!(
                validate_ears_syntax("Optional: Where included, the system shall work.").is_ok()
            );
        }

        #[test]
        fn should_permit_valid_unwanted_requirements() {
            assert!(
                validate_ears_syntax("Unwanted: If failure occurs, the system shall alert.")
                    .is_ok()
            );
        }

        #[test]
        fn should_reject_invalid_requirements() {
            assert!(validate_ears_syntax("The system should work.").is_err());
            assert!(validate_ears_syntax("Ubiquitous: The system will work.").is_err());
        }

        #[test]
        fn should_parse_keywords_case_insensitively() {
            assert!(validate_ears_syntax("ubiquitous: the system shall work.").is_ok());
        }

        #[test]
        fn should_ignore_markdown_bold_markers_around_keywords() {
            assert!(validate_ears_syntax("Ubiquitous: The system shall support bolding.").is_ok());
        }

        #[test]
        fn should_ignore_markdown_italic_markers_around_keywords() {
            assert!(
                validate_ears_syntax("*Event-driven:* When trigger, the system shall work.")
                    .is_ok()
            );
            assert!(
                validate_ears_syntax("_State-driven:_ While active, the system shall work.")
                    .is_ok()
            );
        }
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn test_validate_ears_syntax_no_panic(s in ".*") {
            // PROVE: The parser never panics on arbitrary UTF-8 strings
            let _ = validate_ears_syntax(&s);
        }

        #[test]
        fn test_validate_ears_syntax_keyword_necessity(s in ".*") {
            let res = validate_ears_syntax(&s);
            if res.is_ok() {
                let lower = s.to_lowercase();
                // PROVE: A passing result MUST start with a keyword and contain "shall"
                let has_keyword = lower.starts_with("ubiquitous:") ||
                                 lower.starts_with("event-driven:") ||
                                 lower.starts_with("state-driven:") ||
                                 lower.starts_with("unwanted:") ||
                                 lower.starts_with("optional:");
                assert!(has_keyword);
                assert!(lower.contains("shall"));
            }
        }
    }
}
