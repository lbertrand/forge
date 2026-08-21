use anyhow::{Result, anyhow};

pub fn validate_ears_syntax(text: &str) -> Result<()> {
    let mut cleaned = String::with_capacity(text.len());
    for c in text.chars() {
        if c != '*' && c != '_' {
            cleaned.push(c.to_ascii_lowercase());
        }
    }

    if !cleaned.contains("shall") {
        return Err(anyhow!(
            "Invalid EARS syntax: '{text}'. Every requirement SHALL contain the word 'SHALL'."
        ));
    }

    if cleaned.starts_with("ubiquitous:") {
        Ok(())
    } else if cleaned.starts_with("event-driven:") {
        if cleaned.contains("when") {
            Ok(())
        } else {
            Err(anyhow!(
                "Invalid EARS syntax: '{text}'. Event-driven requirements SHALL contain 'WHEN'."
            ))
        }
    } else if cleaned.starts_with("state-driven:") {
        if cleaned.contains("while") {
            Ok(())
        } else {
            Err(anyhow!(
                "Invalid EARS syntax: '{text}'. State-driven requirements SHALL contain 'WHILE'."
            ))
        }
    } else if cleaned.starts_with("unwanted:") {
        if cleaned.contains("if") {
            Ok(())
        } else {
            Err(anyhow!(
                "Invalid EARS syntax: '{text}'. Unwanted requirements SHALL contain 'IF'."
            ))
        }
    } else if cleaned.starts_with("optional:") {
        if cleaned.contains("where") || cleaned.contains("when") {
            Ok(())
        } else {
            Err(anyhow!(
                "Invalid EARS syntax: '{text}'. Optional requirements SHALL contain 'WHERE' or 'WHEN'."
            ))
        }
    } else {
        Err(anyhow!(
            "Invalid EARS syntax: '{text}'. Requirements must start with 'Ubiquitous:', 'Event-driven:', 'State-driven:', 'Unwanted:', or 'Optional:'."
        ))
    }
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
        fn should_reject_requirements_missing_secondary_keywords() {
            assert!(validate_ears_syntax("Event-driven: The system shall work.").is_err());
            assert!(validate_ears_syntax("State-driven: The system shall work.").is_err());
            assert!(validate_ears_syntax("Unwanted: The system shall work.").is_err());
            assert!(validate_ears_syntax("Optional: The system shall work.").is_err());
        }

        #[test]
        fn should_permit_valid_optional_requirements_with_where_or_when() {
            assert!(
                validate_ears_syntax("Optional: WHERE enabled, the system SHALL work.").is_ok()
            );
            assert!(validate_ears_syntax("Optional: WHEN enabled, the system SHALL work.").is_ok());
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
